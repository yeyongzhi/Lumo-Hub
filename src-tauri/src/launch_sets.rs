use crate::{
    app_icon,
    commands::{launch_resource_inner, saved_icon_path},
    db,
    models::{LaunchSet, LaunchSetFailure, LaunchSetInput, LaunchSetItem, LaunchSetLaunchResult},
    AppState,
};
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use std::{fs, path::Path};
use tauri::{AppHandle, Emitter, State};

const MAX_NAME: usize = 80;
const MAX_DESCRIPTION: usize = 500;
const MAX_ITEMS: usize = 100;
const MAX_SETS: usize = 500;

fn sql<T>(result: rusqlite::Result<T>) -> Result<T, String> {
    result.map_err(|e| format!("本地数据操作失败：{e}"))
}

fn validate_text(name: &str, description: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("应用组名称不能为空".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("应用组名称不能超过 {MAX_NAME} 个字符"));
    }
    if description.trim().chars().count() > MAX_DESCRIPTION {
        return Err(format!("应用组备注不能超过 {MAX_DESCRIPTION} 个字符"));
    }
    Ok(())
}

/// 是否存在启用了开机自启动、且至少有一个已启用有效成员的应用组。
pub fn any_set_autostart(conn: &Connection) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM launch_sets s JOIN launch_set_items i ON i.set_id=s.id AND i.enabled=1 JOIN resources r ON r.id=i.resource_id WHERE s.autostart=1)",
        [],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .unwrap_or(false)
}

// ---------- 图标存取（沿用 icons/ 目录 + 相对路径的安全策略） ----------

fn write_icon(data_dir: &Path, icon_data: &str) -> Result<String, String> {
    const PREFIX: &str = "data:image/png;base64,";
    if !icon_data.starts_with(PREFIX) || icon_data.len() > 3_000_000 {
        return Err("图标格式无效，请使用 PNG 图片".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&icon_data[PREFIX.len()..])
        .map_err(|_| "图标数据无效，请使用 PNG 图片")?;
    let relative = Path::new("icons").join(format!("{}.png", db::id()));
    fs::create_dir_all(data_dir.join("icons")).map_err(|e| format!("无法创建图标目录：{e}"))?;
    fs::write(data_dir.join(&relative), bytes).map_err(|e| format!("无法保存应用组图标：{e}"))?;
    Ok(relative.to_string_lossy().into_owned())
}

fn copy_icon(data_dir: &Path, icon_path: Option<&str>) -> Result<Option<String>, String> {
    let Some(source) = icon_path.and_then(|path| saved_icon_path(data_dir, path)) else {
        return Ok(None);
    };
    let bytes = fs::read(&source).map_err(|e| format!("无法读取应用组图标：{e}"))?;
    let relative = Path::new("icons").join(format!("{}.png", db::id()));
    fs::write(data_dir.join(&relative), bytes).map_err(|e| format!("无法保存应用组图标：{e}"))?;
    Ok(Some(relative.to_string_lossy().into_owned()))
}

fn load_icon_data(data_dir: &Path, icon_path: &Option<String>) -> Option<String> {
    icon_path
        .as_deref()
        .and_then(|path| saved_icon_path(data_dir, path))
        .and_then(|path| fs::read(path).ok())
        .map(|bytes| app_icon::data_url(&bytes))
}

fn remove_icon_file(data_dir: &Path, icon_path: &Option<String>) {
    if let Some(path) = icon_path.as_deref().and_then(|path| saved_icon_path(data_dir, path)) {
        let _ = fs::remove_file(path);
    }
}

// ---------- 数据层（事务化 CRUD，可独立测试） ----------

const SET_COLUMNS: &str = "id,name,icon_path,description,is_favorite,autostart,created_at,updated_at";
const ITEM_QUERY: &str =
    "SELECT i.id,i.set_id,i.resource_id,i.name_snapshot,i.sort_order,i.enabled,r.name,r.kind \
     FROM launch_set_items i LEFT JOIN resources r ON r.id=i.resource_id \
     WHERE i.set_id=?1 ORDER BY i.sort_order, i.id";

fn map_set(row: &rusqlite::Row<'_>) -> rusqlite::Result<LaunchSet> {
    Ok(LaunchSet {
        id: row.get(0)?,
        name: row.get(1)?,
        icon_path: row.get(2)?,
        icon_data: None,
        description: row.get(3)?,
        is_favorite: row.get::<_, i64>(4)? != 0,
        autostart: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        items: vec![],
    })
}

fn load_items(conn: &Connection, set_id: &str) -> Result<Vec<LaunchSetItem>, String> {
    let mut statement = sql(conn.prepare(ITEM_QUERY))?;
    let rows = sql(statement.query_map([set_id], |row| {
        Ok(LaunchSetItem {
            id: row.get(0)?,
            set_id: row.get(1)?,
            resource_id: row.get(2)?,
            name_snapshot: row.get(3)?,
            sort_order: row.get(4)?,
            enabled: row.get::<_, i64>(5)? != 0,
            resource_name: row.get(6)?,
            resource_kind: row.get(7)?,
        })
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub fn list_sets(conn: &Connection, data_dir: &Path) -> Result<Vec<LaunchSet>, String> {
    let mut statement = sql(conn.prepare(&format!(
        "SELECT {SET_COLUMNS} FROM launch_sets ORDER BY is_favorite DESC, name COLLATE NOCASE"
    )))?;
    let rows = sql(statement.query_map([], map_set))?;
    let mut sets = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    for set in &mut sets {
        set.items = load_items(conn, &set.id)?;
        set.icon_data = load_icon_data(data_dir, &set.icon_path);
    }
    Ok(sets)
}

fn replace_items(
    tx: &rusqlite::Transaction<'_>,
    set_id: &str,
    items: &[crate::models::LaunchSetItemInput],
) -> Result<(), String> {
    if items.len() > MAX_ITEMS {
        return Err(format!("一个应用组最多包含 {MAX_ITEMS} 个成员"));
    }
    sql(tx.execute("DELETE FROM launch_set_items WHERE set_id=?1", [set_id]))?;
    let mut seen = std::collections::HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let (snapshot, enabled) = match item.resource_id.as_deref() {
            Some(resource_id) => {
                if resource_id.is_empty() {
                    return Err("成员引用无效".into());
                }
                if !seen.insert(resource_id.to_string()) {
                    return Err("同一应用组不能重复添加同一个启动项".into());
                }
                let name: Option<String> = sql(
                    tx.query_row("SELECT name FROM resources WHERE id=?1", [resource_id], |row| {
                        row.get(0)
                    })
                    .optional(),
                )?;
                let Some(name) = name else {
                    return Err("所选启动项已不存在，请刷新后重试".into());
                };
                (name, item.enabled)
            }
            None => {
                // 失效成员保留名称快照，等待用户移除或重新关联。
                let snapshot = item.name_snapshot.trim();
                if snapshot.is_empty() {
                    return Err("失效成员缺少名称快照".into());
                }
                (snapshot.to_string(), item.enabled)
            }
        };
        sql(tx.execute(
            "INSERT INTO launch_set_items(id,set_id,resource_id,name_snapshot,sort_order,enabled) VALUES(?1,?2,?3,?4,?5,?6)",
            params![db::id(), set_id, item.resource_id, snapshot, index as i64, i64::from(enabled)],
        ))?;
    }
    Ok(())
}

fn enabled_valid_member_count(conn: &Connection, set_id: &str) -> Result<i64, String> {
    sql(conn.query_row(
        "SELECT COUNT(*) FROM launch_set_items i JOIN resources r ON r.id=i.resource_id WHERE i.set_id=?1 AND i.enabled=1",
        [set_id],
        |row| row.get(0),
    ))
}

/// 在事务提交前协调注册表的回调；收到事务连接用于读取变更后的自启动需求。
type CommitHook<'a> = &'a mut dyn FnMut(&Connection) -> Result<(), String>;

pub fn create_set(
    conn: &mut Connection,
    data_dir: &Path,
    value: LaunchSetInput,
    on_before_commit: CommitHook<'_>,
) -> Result<LaunchSet, String> {
    validate_text(&value.name, &value.description)?;
    let total: i64 = sql(conn.query_row("SELECT COUNT(*) FROM launch_sets", [], |r| r.get(0)))?;
    if total >= MAX_SETS as i64 {
        return Err(format!("应用组数量已达上限（{MAX_SETS} 个）"));
    }
    let now = db::timestamp();
    let id = db::id();
    let icon_path = match &value.icon_data {
        Some(Some(data)) => Some(write_icon(data_dir, data)?),
        _ => None,
    };
    let result = (|| {
        let tx = sql(conn.transaction())?;
        sql(tx.execute(
            "INSERT INTO launch_sets(id,name,icon_path,description,is_favorite,autostart,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",
            params![
                id,
                value.name.trim(),
                icon_path,
                value.description.trim(),
                i64::from(value.is_favorite),
                i64::from(value.autostart),
                now
            ],
        ))?;
        replace_items(&tx, &id, &value.items)?;
        if value.autostart && enabled_valid_member_count(&tx, &id)? == 0 {
            return Err("应用组没有已启用的有效成员，不能开启开机自启动".into());
        }
        on_before_commit(&tx)?;
        sql(tx.commit())?;
        Ok(())
    })();
    if let Err(error) = result {
        if let Some(path) = icon_path.as_deref().and_then(|path| saved_icon_path(data_dir, path)) {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    finish_set(conn, data_dir, id, value.name.trim().into(), icon_path, value.description.trim().into(), value.is_favorite, value.autostart, now)
}

pub fn update_set(
    conn: &mut Connection,
    data_dir: &Path,
    id: &str,
    value: LaunchSetInput,
    on_before_commit: CommitHook<'_>,
) -> Result<LaunchSet, String> {
    validate_text(&value.name, &value.description)?;
    let existing: Option<Option<String>> = sql(
        conn.query_row("SELECT icon_path FROM launch_sets WHERE id=?1", [id], |row| {
            row.get::<_, Option<String>>(0)
        })
        .optional(),
    )?;
    let Some(old_icon) = existing else {
        return Err("找不到这个应用组。".into());
    };
    let now = db::timestamp();
    let icon_path = match &value.icon_data {
        None => old_icon.clone(),
        Some(None) => None,
        Some(Some(data)) => Some(write_icon(data_dir, data)?),
    };
    let result = (|| {
        let tx = sql(conn.transaction())?;
        let changed = sql(tx.execute(
            "UPDATE launch_sets SET name=?1,icon_path=?2,description=?3,is_favorite=?4,autostart=?5,updated_at=?6 WHERE id=?7",
            params![
                value.name.trim(),
                icon_path,
                value.description.trim(),
                i64::from(value.is_favorite),
                i64::from(value.autostart),
                now,
                id
            ],
        ))?;
        if changed == 0 {
            return Err("找不到这个应用组。".into());
        }
        replace_items(&tx, id, &value.items)?;
        if value.autostart && enabled_valid_member_count(&tx, id)? == 0 {
            return Err("请先关闭开机自启动，或至少启用一个有效成员后再保存".into());
        }
        on_before_commit(&tx)?;
        sql(tx.commit())?;
        Ok(())
    })();
    if let Err(error) = result {
        // 只有本次新写入的图标需要清理；沿用旧图标时不动文件。
        if matches!(value.icon_data, Some(Some(_))) {
            if let Some(path) = icon_path.as_deref().and_then(|path| saved_icon_path(data_dir, path)) {
                let _ = fs::remove_file(path);
            }
        }
        return Err(error);
    }
    // 成功后清理被替换或清除的旧图标。
    if let Some(old) = &old_icon {
        if icon_path.as_deref() != Some(old.as_str()) {
            remove_icon_file(data_dir, &Some(old.clone()));
        }
    }
    finish_set(conn, data_dir, id.to_string(), value.name.trim().into(), icon_path, value.description.trim().into(), value.is_favorite, value.autostart, now)
}

#[allow(clippy::too_many_arguments)]
fn finish_set(
    conn: &Connection,
    data_dir: &Path,
    id: String,
    name: String,
    icon_path: Option<String>,
    description: String,
    is_favorite: bool,
    autostart: bool,
    updated_at: String,
) -> Result<LaunchSet, String> {
    let mut set = LaunchSet {
        id,
        name,
        icon_path,
        icon_data: None,
        description,
        is_favorite,
        autostart,
        created_at: updated_at.clone(),
        updated_at,
        items: vec![],
    };
    set.icon_data = load_icon_data(data_dir, &set.icon_path);
    set.items = load_items(conn, &set.id)?;
    Ok(set)
}

/// 复制应用组：新建 ID、复制图标文件与成员引用，自启动强制关闭。
pub fn duplicate_set(
    conn: &mut Connection,
    data_dir: &Path,
    id: &str,
    on_before_commit: CommitHook<'_>,
) -> Result<LaunchSet, String> {
    let source: Option<(String, Option<String>, String, bool)> = sql(
        conn.query_row(
            "SELECT name,icon_path,description,is_favorite FROM launch_sets WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, i64>(3)? != 0)),
        )
        .optional(),
    )?;
    let Some((name, source_icon, description, is_favorite)) = source else {
        return Err("找不到这个应用组。".into());
    };
    let items = load_items(conn, id)?;
    let new_id = db::id();
    let now = db::timestamp();
    let icon_path = copy_icon(data_dir, source_icon.as_deref())?;
    let result = (|| {
        let tx = sql(conn.transaction())?;
        sql(tx.execute(
            "INSERT INTO launch_sets(id,name,icon_path,description,is_favorite,autostart,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,0,?6,?6)",
            params![new_id, name, icon_path, description, i64::from(is_favorite), now],
        ))?;
        for item in &items {
            sql(tx.execute(
                "INSERT INTO launch_set_items(id,set_id,resource_id,name_snapshot,sort_order,enabled) VALUES(?1,?2,?3,?4,?5,?6)",
                params![db::id(), new_id, item.resource_id, item.name_snapshot, item.sort_order, i64::from(item.enabled)],
            ))?;
        }
        on_before_commit(&tx)?;
        sql(tx.commit())?;
        Ok(())
    })();
    if let Err(error) = result {
        if let Some(path) = icon_path.as_deref().and_then(|path| saved_icon_path(data_dir, path)) {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    finish_set(conn, data_dir, new_id, name, icon_path, description, is_favorite, false, now)
}

/// 删除应用组（级联删除成员），返回需要清理的图标相对路径。
pub fn delete_set(conn: &mut Connection, id: &str, on_before_commit: CommitHook<'_>) -> Result<Option<String>, String> {
    let tx = sql(conn.transaction())?;
    let icon: Option<Option<String>> = sql(
        tx.query_row("SELECT icon_path FROM launch_sets WHERE id=?1", [id], |row| {
            row.get::<_, Option<String>>(0)
        })
        .optional(),
    )?;
    let Some(icon) = icon else {
        return Err("找不到这个应用组。".into());
    };
    sql(tx.execute("DELETE FROM launch_sets WHERE id=?1", [id]))?;
    on_before_commit(&tx)?;
    sql(tx.commit())?;
    Ok(icon)
}

// ---------- 启动 ----------

fn enabled_members(conn: &Connection, set_id: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut statement = sql(conn.prepare(
        "SELECT name_snapshot,resource_id FROM launch_set_items WHERE set_id=?1 AND enabled=1 ORDER BY sort_order, id",
    ))?;
    let rows = sql(statement.query_map([set_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    }))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

fn launch_members(
    members: Vec<(String, Option<String>)>,
    mut launch: impl FnMut(&str) -> Result<(), String>,
) -> LaunchSetLaunchResult {
    let mut result = LaunchSetLaunchResult { total: members.len(), launched: vec![], failed: vec![] };
    for (name, resource_id) in members {
        let outcome = match resource_id {
            Some(id) => launch(&id),
            None => Err("成员已失效，请重新关联".into()),
        };
        match outcome {
            Ok(()) => result.launched.push(name),
            Err(error) => result.failed.push(LaunchSetFailure { name, error }),
        }
    }
    result
}

/// 启动一个应用组。调用方必须已持有 `data_operation`；内部管理防重复触发守卫。
fn launch_set_locked(
    app: &tauri::AppHandle,
    state: &AppState,
    id: &str,
) -> Result<LaunchSetLaunchResult, String> {
    {
        let mut guard = state.launching_sets.lock().map_err(|_| "应用组状态不可用")?;
        if !guard.insert(id.to_string()) {
            return Err("该应用组正在启动中，请稍候".into());
        }
    }
    let result = (|| {
        let members: Vec<(String, Option<String>)> = {
            let conn = state.db.lock().map_err(|_| "数据库不可用")?;
            sql(conn.query_row("SELECT 1 FROM launch_sets WHERE id=?1", [id], |row| row.get::<_, i64>(0)))
                .map_err(|_| "找不到这个应用组。")?;
            // 锁内读取成员快照后立即释放数据库锁，再逐项发起启动。
            enabled_members(&conn, id)?
        };
        if members.is_empty() {
            return Err("该应用组没有已启用的成员，无法启动".into());
        }
        Ok(launch_members(members, |resource_id| {
            launch_resource_inner(app, state, resource_id).map(|_| ())
        }))
    })();
    if let Ok(mut guard) = state.launching_sets.lock() {
        guard.remove(id);
    }
    result
}

/// 登录自启动：逐个启动启用自启动的组，返回需要向用户展示的失败摘要。
pub fn launch_enabled_sets(app: &tauri::AppHandle, state: &AppState) -> Vec<String> {
    let sets: Vec<(String, String)> = {
        let Ok(conn) = state.db.lock() else {
            return vec!["数据库不可用，应用组开机启动已跳过".into()];
        };
        let mut statement = match conn
            .prepare("SELECT id,name FROM launch_sets WHERE autostart=1 ORDER BY name COLLATE NOCASE")
        {
            Ok(statement) => statement,
            Err(error) => return vec![format!("数据库不可用，应用组开机启动已跳过：{error}")],
        };
        let rows = match statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }) {
            Ok(rows) => rows,
            Err(error) => return vec![format!("读取应用组失败：{error}")],
        };
        match rows.collect::<rusqlite::Result<Vec<_>>>() {
            Ok(rows) => rows,
            Err(error) => return vec![format!("读取应用组失败：{error}")],
        }
    };
    let _operation = match state.data_operation.lock() {
        Ok(guard) => guard,
        Err(_) => return vec!["数据操作状态不可用，应用组开机启动已跳过".into()],
    };
    let mut summaries = vec![];
    for (id, name) in sets {
        match launch_set_locked(app, state, &id) {
            Ok(result) => {
                if !result.failed.is_empty() {
                    let detail = result
                        .failed
                        .iter()
                        .map(|failure| format!("{}（{}）", failure.name, failure.error))
                        .collect::<Vec<_>>()
                        .join("；");
                    summaries.push(format!("应用组「{name}」：{detail}"));
                }
            }
            Err(error) => summaries.push(format!("应用组「{name}」：{error}")),
        }
    }
    summaries
}

// ---------- Tauri 命令 ----------

fn with_autostart_coordination(
    product_autostart: bool,
    previous_desired: bool,
) -> (
    std::cell::Cell<bool>,
    impl FnMut(&Connection) -> Result<(), String>,
) {
    let changed = std::cell::Cell::new(false);
    let cell = changed.clone();
    (
        changed,
        move |conn: &Connection| -> Result<(), String> {
            let desired =
                crate::desktop::desired_autostart(product_autostart, any_set_autostart(conn));
            if desired != previous_desired {
                crate::desktop::apply_autostart_state(desired)?;
                cell.set(true);
            }
            Ok(())
        },
    )
}

fn emit_changed(app: &AppHandle) {
    let _ = app.emit("lumo-launch-sets-changed", ());
}

#[tauri::command]
pub fn list_launch_sets(state: State<'_, AppState>) -> Result<Vec<LaunchSet>, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    let data_dir = {
        state
            .data_dir
            .lock()
            .map_err(|_| "数据路径状态不可用")?
            .clone()
    };
    let conn = state.db.lock().map_err(|_| "数据库不可用")?;
    list_sets(&conn, &data_dir)
}

#[tauri::command]
pub fn create_launch_set(
    app: AppHandle,
    state: State<'_, AppState>,
    value: LaunchSetInput,
) -> Result<LaunchSet, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    #[cfg(not(windows))]
    if value.autostart {
        return Err("此平台尚不支持开机自启动".into());
    }
    let data_dir = {
        state
            .data_dir
            .lock()
            .map_err(|_| "数据路径状态不可用")?
            .clone()
    };
    let product_autostart = {
        state
            .settings
            .lock()
            .map_err(|_| "设置状态不可用")?
            .product
            .autostart
    };
    let previous_desired = {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        crate::desktop::desired_autostart(product_autostart, any_set_autostart(&conn))
    };
    let (changed, mut hook) = with_autostart_coordination(product_autostart, previous_desired);
    let mut guard = state.db.lock().map_err(|_| "数据库不可用")?;
    match create_set(&mut guard, &data_dir, value, &mut hook) {
        Ok(set) => {
            emit_changed(&app);
            Ok(set)
        }
        Err(error) => {
            if changed.get() {
                let _ = crate::desktop::apply_autostart_state(previous_desired);
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub fn update_launch_set(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    value: LaunchSetInput,
) -> Result<LaunchSet, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    #[cfg(not(windows))]
    if value.autostart {
        return Err("此平台尚不支持开机自启动".into());
    }
    let data_dir = {
        state
            .data_dir
            .lock()
            .map_err(|_| "数据路径状态不可用")?
            .clone()
    };
    let product_autostart = {
        state
            .settings
            .lock()
            .map_err(|_| "设置状态不可用")?
            .product
            .autostart
    };
    let previous_desired = {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        crate::desktop::desired_autostart(product_autostart, any_set_autostart(&conn))
    };
    let (changed, mut hook) = with_autostart_coordination(product_autostart, previous_desired);
    let mut guard = state.db.lock().map_err(|_| "数据库不可用")?;
    match update_set(&mut guard, &data_dir, &id, value, &mut hook) {
        Ok(set) => {
            emit_changed(&app);
            Ok(set)
        }
        Err(error) => {
            if changed.get() {
                let _ = crate::desktop::apply_autostart_state(previous_desired);
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub fn duplicate_launch_set(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<LaunchSet, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    let data_dir = {
        state
            .data_dir
            .lock()
            .map_err(|_| "数据路径状态不可用")?
            .clone()
    };
    let product_autostart = {
        state
            .settings
            .lock()
            .map_err(|_| "设置状态不可用")?
            .product
            .autostart
    };
    let previous_desired = {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        crate::desktop::desired_autostart(product_autostart, any_set_autostart(&conn))
    };
    let (changed, mut hook) = with_autostart_coordination(product_autostart, previous_desired);
    let mut guard = state.db.lock().map_err(|_| "数据库不可用")?;
    match duplicate_set(&mut guard, &data_dir, &id, &mut hook) {
        Ok(set) => {
            emit_changed(&app);
            Ok(set)
        }
        Err(error) => {
            if changed.get() {
                let _ = crate::desktop::apply_autostart_state(previous_desired);
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub fn delete_launch_set(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    let data_dir = {
        state
            .data_dir
            .lock()
            .map_err(|_| "数据路径状态不可用")?
            .clone()
    };
    let product_autostart = {
        state
            .settings
            .lock()
            .map_err(|_| "设置状态不可用")?
            .product
            .autostart
    };
    let previous_desired = {
        let conn = state.db.lock().map_err(|_| "数据库不可用")?;
        crate::desktop::desired_autostart(product_autostart, any_set_autostart(&conn))
    };
    let (changed, mut hook) = with_autostart_coordination(product_autostart, previous_desired);
    let mut guard = state.db.lock().map_err(|_| "数据库不可用")?;
    match delete_set(&mut guard, &id, &mut hook) {
        Ok(icon) => {
            drop(guard);
            if let Some(path) = icon.as_deref().and_then(|path| saved_icon_path(&data_dir, path)) {
                let _ = fs::remove_file(path);
            }
            emit_changed(&app);
            Ok(())
        }
        Err(error) => {
            if changed.get() {
                let _ = crate::desktop::apply_autostart_state(previous_desired);
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub fn launch_launch_set(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<LaunchSetLaunchResult, String> {
    let _operation = state.data_operation.lock().map_err(|_| "数据操作状态不可用")?;
    launch_set_locked(&app, &state, &id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::LaunchSetItemInput;

    #[test]
    fn launch_continues_after_missing_or_failed_members() {
        let members = vec![
            ("失效".into(), None),
            ("失败".into(), Some("bad".into())),
            ("成功".into(), Some("good".into())),
        ];
        let mut called = Vec::new();
        let result = launch_members(members, |id| {
            called.push(id.to_owned());
            if id == "bad" { Err("启动失败".into()) } else { Ok(()) }
        });
        assert_eq!(called, ["bad", "good"]);
        assert_eq!(result.total, 3);
        assert_eq!(result.launched, ["成功"]);
        assert_eq!(result.failed.len(), 2);
        assert_eq!(result.failed[0].name, "失效");
        assert_eq!(result.failed[1].name, "失败");
    }

    struct TestDatabase(rusqlite::Connection);
    impl TestDatabase {
        fn new() -> Self {
            Self(crate::db::open(Path::new(":memory:")).unwrap())
        }
        fn add_resource(&self, id: &str, name: &str) {
            self.0.execute(
                "INSERT INTO resources(id,name,kind,target,created_at,updated_at) VALUES(?1,?2,'app',?3,'t','t')",
                params![id, name, format!("C:/test-{id}.exe")],
            ).unwrap();
        }
        fn input(name: &str, items: Vec<LaunchSetItemInput>) -> LaunchSetInput {
            LaunchSetInput {
                name: name.into(),
                description: String::new(),
                is_favorite: false,
                autostart: false,
                items,
                icon_data: None,
            }
        }
    }

    fn item(resource_id: Option<&str>, enabled: bool) -> LaunchSetItemInput {
        LaunchSetItemInput {
            resource_id: resource_id.map(String::from),
            // 有效成员的快照由后端写入资源当前名称，这里仅为失效成员提供占位。
            name_snapshot: resource_id.map(|_| String::new()).unwrap_or_else(|| "旧名称".into()),
            enabled,
        }
    }

    #[test]
    fn create_update_and_duplicate_keep_members_consistent() {
        let mut db = TestDatabase::new();
        db.add_resource("r1", "编辑器");
        db.add_resource("r2", "浏览器");
        let data_dir = std::env::temp_dir().join(format!("lumo-sets-test-{}", db::id()));
        fs::create_dir_all(&data_dir).unwrap();

        let mut hook = |_: &Connection| Ok::<(), String>(());
        let created = create_set(&mut db.0, &data_dir, TestDatabase::input("开始工作", vec![item(Some("r1"), true), item(Some("r2"), false)]), &mut hook).unwrap();
        assert_eq!(created.items.len(), 2);
        assert_eq!(created.items[0].name_snapshot, "编辑器");
        assert_eq!(created.items[0].resource_name.as_deref(), Some("编辑器"));
        assert!(created.items[0].enabled && !created.items[1].enabled);

        // 重复添加同一资源被拒绝。
        let error = create_set(&mut db.0, &data_dir, TestDatabase::input("重复", vec![item(Some("r1"), true), item(Some("r1"), true)]), &mut hook).unwrap_err();
        assert!(error.contains("重复添加"), "{error}");

        // 空组允许保存。
        let empty = create_set(&mut db.0, &data_dir, TestDatabase::input("空组", vec![]), &mut hook).unwrap();
        assert!(empty.items.is_empty());

        // 自启动要求至少一个已启用的有效成员。
        let error = update_set(&mut db.0, &data_dir, &empty.id, serde_json::from_value(serde_json::json!({"name":"空组","autostart":true})).unwrap(), &mut hook).unwrap_err();
        assert!(error.contains("开机自启动"), "{error}");

        // 更新成员排序与启用状态，快照跟随资源当前名称。
        let updated = update_set(&mut db.0, &data_dir, &created.id, serde_json::from_value(serde_json::json!({
            "name":"开始工作","autostart":true,
            "items":[{"resource_id":"r2","enabled":true},{"resource_id":"r1","enabled":false}]
        })).unwrap(), &mut hook).unwrap();
        assert!(updated.autostart);
        assert_eq!(updated.items[0].name_snapshot, "浏览器");
        assert!(!updated.items[1].enabled);
        assert!(any_set_autostart(&db.0));

        // 复制后副本自启动关闭、成员一致。
        let copy = duplicate_set(&mut db.0, &data_dir, &created.id, &mut hook).unwrap();
        assert!(!copy.autostart);
        assert_eq!(copy.items.len(), updated.items.len());
        assert_ne!(copy.id, created.id);

        // 删除资源后成员失效但保留快照；列表中可见失效状态。
        db.0.execute("DELETE FROM resources WHERE id='r1'", []).unwrap();
        let listed = list_sets(&db.0, &data_dir).unwrap();
        let original = listed.iter().find(|set| set.id == created.id).unwrap();
        // 外键 ON DELETE SET NULL：失效成员以 resource_id 为空 + 名称快照的形式保留。
        let invalid = original.items.iter().find(|item| item.resource_id.is_none()).unwrap();
        assert!(invalid.resource_name.is_none());
        assert_eq!(invalid.name_snapshot, "编辑器");
        // 全部成员失效后组的自启动需求消失。
        db.0.execute("UPDATE launch_sets SET autostart=1 WHERE id=?", params![copy.id]).unwrap();
        db.0.execute("DELETE FROM resources WHERE id='r2'", []).unwrap();
        assert!(!any_set_autostart(&db.0));

        // 删除组后成员级联删除。
        let icon = delete_set(&mut db.0, &created.id, &mut hook).unwrap();
        assert!(icon.is_none());
        let remaining: i64 = db.0.query_row("SELECT COUNT(*) FROM launch_set_items WHERE set_id=?1", params![created.id], |r| r.get(0)).unwrap();
        assert_eq!(remaining, 0);

        fs::remove_dir_all(&data_dir).ok();
    }

    #[test]
    fn invalid_names_and_oversized_members_are_rejected() {
        let mut db = TestDatabase::new();
        let data_dir = std::env::temp_dir().join(format!("lumo-sets-test-{}", db::id()));
        let mut hook = |_: &Connection| Ok::<(), String>(());
        let blank: LaunchSetInput = serde_json::from_str(r#"{"name":"   "}"#).unwrap();
        assert!(create_set(&mut db.0, &data_dir, blank, &mut hook).is_err());
        let long: LaunchSetInput = serde_json::from_value(serde_json::json!({"name": "长".repeat(MAX_NAME + 1)})).unwrap();
        assert!(create_set(&mut db.0, &data_dir, long, &mut hook).is_err());
        let items: Vec<LaunchSetItemInput> = (0..=MAX_ITEMS)
            .map(|_| item(Some("r1"), true))
            .collect();
        db.add_resource("r1", "编辑器");
        let too_many = TestDatabase::input("过多", items);
        assert!(create_set(&mut db.0, &data_dir, too_many, &mut hook).is_err());
        fs::remove_dir_all(&data_dir).ok();
    }
}
