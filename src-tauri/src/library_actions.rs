use crate::{db, AppState};
use rusqlite::params;
use tauri::State;

#[tauri::command]
pub fn reveal_resource(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|_| "数据库不可用")?;
    let (kind, target): (String, String) = conn
        .query_row("SELECT kind,target FROM resources WHERE id=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(|e| e.to_string())?;
    if kind == "web" {
        return Err("网页没有本地文件夹".into());
    }
    if crate::app_scan::apps_folder_id(&target).is_some() {
        std::process::Command::new("explorer.exe").arg("shell:AppsFolder").spawn().map_err(|e|e.to_string())?;
        return Ok(());
    }
    if !std::path::Path::new(&target).exists() {
        return Err("路径已失效，请重新定位".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(target).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn batch_resources(
    state: State<'_, AppState>,
    ids: Vec<String>,
    action: String,
    group_id: Option<String>,
) -> Result<(), String> {
    if ids.is_empty() || ids.len() > 10000 {
        return Err("请选择有效的启动项".into());
    }
    if !["move", "favorite", "unfavorite", "delete"].contains(&action.as_str()) {
        return Err("批量操作无效".into());
    }
    let _op = state.data_operation.lock().map_err(|_| "数据操作不可用")?;
    let mut conn = state.db.lock().map_err(|_| "数据库不可用")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut removed_icons = Vec::<String>::new();
    for id in ids {
        if action == "delete" {
            let icon: Option<String> = tx
                .query_row("SELECT icon_path FROM resources WHERE id=?1", [&id], |r| {
                    r.get(0)
                })
                .map_err(|_| "启动项已不存在，所有操作已撤销。")?;
            if let Some(icon) = icon {
                removed_icons.push(icon);
            }
        }
        let count = match action.as_str() {
            "move" => tx.execute(
                "UPDATE resources SET group_id=?1,updated_at=?2 WHERE id=?3",
                params![group_id, db::timestamp(), id],
            ),
            "delete" => tx.execute("DELETE FROM resources WHERE id=?1", [id]),
            _ => tx.execute(
                "UPDATE resources SET is_favorite=?1,updated_at=?2 WHERE id=?3",
                params![i64::from(action == "favorite"), db::timestamp(), id],
            ),
        }
        .map_err(|e| e.to_string())?;
        if count == 0 {
            return Err("部分启动项已不存在，请刷新后重试。所有操作已撤销。".into());
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    drop(conn);
    let root = state.data_dir.lock().map_err(|_| "路径不可用")?.clone();
    for icon in removed_icons {
        let path = std::path::Path::new(&icon);
        if path.parent() == Some(std::path::Path::new("icons"))
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            let _ = std::fs::remove_file(root.join(path));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn resource_health(state: State<'_,AppState>)->Result<std::collections::HashMap<String,bool>,String>{
    let rows={let db=state.db.lock().map_err(|_|"数据库不可用")?;let mut stmt=db.prepare("SELECT id,target FROM resources WHERE kind!='web'").map_err(|e|e.to_string())?;let rows=stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?;rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?};
    tauri::async_runtime::spawn_blocking(move||{
        let shell_targets=if rows.iter().any(|(_,target)|crate::app_scan::apps_folder_id(target).is_some()) { crate::app_scan::registered_shell_targets()? } else { std::collections::HashSet::new() };
        let links=crate::app_scan::resolve_shortcuts(&rows.iter().map(|(_,target)|target.clone()).collect::<Vec<_>>())?;
        Ok(rows.into_iter().map(|(id,target)|{
            let exists=if crate::app_scan::apps_folder_id(&target).is_some() { shell_targets.contains(&crate::app_scan::path_key(&target)) }
                else { std::path::Path::new(&target).exists()&&links.get(&crate::app_scan::path_key(&target)).is_none_or(|link|std::path::Path::new(&link.target).exists()) };
            (id,exists)
        }).collect())
    }).await.map_err(|e|e.to_string())?
}

// ---------- 管理员启动 ----------

/// 管理员启动仅支持明确的本地 EXE：快捷方式、UWP 应用、网页与普通文件一律不提供提权，
/// 避免把不确定目标交给 UAC。
fn validate_elevation_target(kind: &str, target: &str) -> Result<(), String> {
    if kind != "app" {
        return Err("只有本地应用支持以管理员身份打开".into());
    }
    let path = std::path::Path::new(target);
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
    {
        return Err("快捷方式暂不支持以管理员身份打开；请定位到原始 EXE 程序".into());
    }
    if !path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return Err("只有 EXE 程序支持以管理员身份打开".into());
    }
    if !path.exists() {
        return Err(format!("路径已失效：{target}"));
    }
    Ok(())
}

/// 把启动参数列表组合为 ShellExecute 的 lpParameters 命令行；含空白或引号的参数加引号。
fn join_launch_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| {
            if argument.is_empty() {
                "\"\"".to_string()
            } else if argument.chars().any(|c| c.is_whitespace() || c == '"') {
                format!("\"{}\"", argument.replace('"', "\\\""))
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(windows)]
fn shell_execute_runas(
    target: &str,
    parameters: &str,
    working_directory: &str,
) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW, SHELLEXECUTEINFOW_0};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let file = HSTRING::from(target);
    let verb = HSTRING::from("runas");
    let params = HSTRING::from(parameters);
    let directory = HSTRING::from(working_directory);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: 0,
        hwnd: Default::default(),
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(directory.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        hInstApp: Default::default(),
        lpIDList: std::ptr::null_mut(),
        lpClass: PCWSTR::null(),
        hkeyClass: Default::default(),
        dwHotKey: 0,
        Anonymous: SHELLEXECUTEINFOW_0 {
            hIcon: Default::default(),
        },
        hProcess: Default::default(),
    };
    // 用户在 UAC 弹窗中选择“否”时以 ERROR_CANCELLED 失败，这里如实反馈而不是静默忽略。
    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) => Ok(()),
        Err(error) => {
            if error.code() == windows_core::HRESULT::from_win32(ERROR_CANCELLED.0) {
                Err("已取消管理员启动".into())
            } else {
                Err(format!("无法以管理员身份启动：{error}"))
            }
        }
    }
}

#[cfg(not(windows))]
fn shell_execute_runas(_target: &str, _parameters: &str, _working_directory: &str) -> Result<(), String> {
    Err("此平台不支持管理员启动".into())
}

#[tauri::command]
pub fn launch_resource_elevated(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作不可用")?;
    let (kind, target): (String, String) = {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        conn.query_row("SELECT kind,target FROM resources WHERE id=?1", [&id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(|e| format!("找不到这个启动项。{e}"))?
    };
    validate_elevation_target(&kind, &target)?;
    let options: crate::library_tools::LaunchOptions = state
        .settings
        .lock()
        .map_err(|_| "设置不可用")?
        .client
        .get(&format!("lumo-resource-options-{id}"))
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| "启动选项无效")?
        .unwrap_or_default();
    if !options.working_directory.is_empty()
        && !std::path::Path::new(&options.working_directory).is_dir()
    {
        return Err("工作目录不存在".into());
    }
    let parameters = join_launch_arguments(&options.arguments);
    shell_execute_runas(&target, &parameters, &options.working_directory)?;
    let opened_at = crate::db::timestamp();
    {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        conn.execute(
            "UPDATE resources SET last_opened_at=?1,usage_count=usage_count+1 WHERE id=?2",
            rusqlite::params![opened_at, id],
        )
        .map_err(|e| e.to_string())?;
    }
    let _ = tauri::Emitter::emit(&app, "lumo-resources-changed", ());
    Ok(opened_at)
}

#[cfg(test)]
mod elevation_tests {
    use super::*;

    #[test]
    fn elevation_only_supports_local_exe_targets() {
        // 存在性校验需要真实路径：用测试进程自身的 EXE 作为有效目标。
        let existing = std::env::current_exe().unwrap();
        assert!(validate_elevation_target("app", &existing.to_string_lossy()).is_ok());
        assert!(validate_elevation_target("app", "C:/tools/link.lnk").is_err());
        assert!(validate_elevation_target("app", "C:/tools/doc.txt").is_err());
        assert!(validate_elevation_target("app", "C:/missing/app.exe").is_err());
        assert!(validate_elevation_target("web", "https://example.com").is_err());
        assert!(validate_elevation_target("file", "C:/tools/doc.txt").is_err());
    }

    #[test]
    fn launch_arguments_are_quoted_for_command_line() {
        assert_eq!(join_launch_arguments(&[]), "");
        assert_eq!(join_launch_arguments(&["--profile".into(), "work".into()]), "--profile work");
        assert_eq!(
            join_launch_arguments(&["--user-data-dir".into(), "C:/Program Files/x".into()]),
            "--user-data-dir \"C:/Program Files/x\""
        );
        assert_eq!(join_launch_arguments(&["".into()]), "\"\"");
    }
}
