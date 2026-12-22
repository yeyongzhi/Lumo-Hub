use crate::{models::SearchResult, AppState};
use pinyin::ToPinyin;
use rusqlite::Connection;
use tauri::State;

fn phonetic_keys(text: &str) -> (String, String) {
    use std::{collections::HashMap, sync::{Mutex, OnceLock}};
    static CACHE: OnceLock<Mutex<HashMap<String, (String, String)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(cache) = cache.lock() {
        if let Some(keys) = cache.get(text) { return keys.clone(); }
    }
    let mut initials = String::new();
    let mut full = String::new();
    for ch in text.chars() {
        if let Some(py) = ch.to_pinyin() {
            let plain = py.plain();
            initials.push(plain.chars().next().unwrap());
            full.push_str(plain);
        } else if ch.is_alphanumeric() {
            initials.push(ch);
            full.push(ch);
        }
    }
    let keys = (initials, full);
    if let Ok(mut cache) = cache.lock() {
        if cache.len() >= 4096 { cache.clear(); }
        cache.insert(text.to_string(), keys.clone());
    }
    keys
}

/// 匹配等级：0 名称完全匹配、1 名称前缀、2 名称包含、3 别名包含、4 拼音、5 路径命中。
/// 返回 None 表示不匹配。空查询视为匹配（等级 2，由调用方决定空查询语义）。
pub fn match_level(name: &str, aliases: &str, target: &str, query: &str) -> Option<u32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(2);
    }
    let name_lower = name.to_lowercase();
    let level = if name_lower == query {
        0
    } else if name_lower.starts_with(&query) {
        1
    } else if name_lower.contains(&query) {
        2
    } else {
        let aliases_lower = aliases.to_lowercase();
        let alias_level = aliases_lower.contains(&query).then_some(3);
        let text = format!("{name} {aliases}").to_lowercase();
        let (initials, full) = phonetic_keys(&text);
        let pinyin_level = (initials.contains(&query) || full.contains(&query)).then_some(4);
        let path_level = (!target.is_empty() && target.to_lowercase().contains(&query)).then_some(5);
        alias_level.or(pinyin_level).or(path_level)?
    };
    Some(level)
}

/// 兼容保留的布尔匹配入口；生产路径已改用 match_level 以获得排序等级。
#[allow(dead_code)]
pub fn matches(name: &str, aliases: &str, target: &str, query: &str) -> bool {
    match_level(name, aliases, target, query).is_some()
}

pub fn excerpt(content: &str, query: &str) -> String {
    let chars:Vec<char>=content.chars().collect();
    let needle=query.trim().to_lowercase();
    let index=chars.windows(needle.chars().count().max(1)).position(|part|part.iter().collect::<String>().to_lowercase()==needle).unwrap_or(0);
    let start=index.saturating_sub(30);
    let body:String=chars.iter().skip(start).take(120).collect();
    format!("{}{}{}",if start>0{"…"}else{""},body,if start+120<chars.len(){"…"}else{""})
}

/// 统一搜索最终排序：按匹配等级稳定排序；同等级保留调用方传入的既有顺序
/// （收藏、使用次数、最近使用等），不同类型无法比较使用频率时不交换相对位置。
pub fn rank(results: &mut [SearchResult], _query: &str) {
    results.sort_by_key(|item| item.level);
}

pub fn find_resources(db: &Connection, query: &str) -> Result<Vec<SearchResult>, String> {
    let mut statement = db.prepare("SELECT id,name,target,aliases,is_favorite,usage_count,last_opened_at FROM resources ORDER BY is_favorite DESC,usage_count DESC,last_opened_at DESC,name COLLATE NOCASE").map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for row in rows {
        let (id, title, target, aliases) = row.map_err(|e| e.to_string())?;
        // 应用库搜索允许路径命中（等级 5），统一搜索则不匹配路径以避免偶然结果。
        let Some(level) = match_level(&title, &aliases, &target, query) else {
            continue;
        };
        results.push(SearchResult {
            id,
            title,
            subtitle: target,
            kind: "resource".into(),
            level,
        });
    }
    // 同等级内保留 SQL 传入的收藏/使用/最近顺序；等级稳定排序不交换同级元素。
    results.sort_by_key(|item| item.level);
    Ok(results)
}

fn find_resources_for_unified_search(db: &Connection, query: &str) -> Result<Vec<SearchResult>, String> {
    let mut statement = db.prepare("SELECT id,name,target,aliases FROM resources ORDER BY is_favorite DESC,usage_count DESC,last_opened_at DESC,name COLLATE NOCASE").map_err(|e| e.to_string())?;
    let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?))).map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for row in rows {
        let (id, title, target, aliases) = row.map_err(|e| e.to_string())?;
        let Some(level) = match_level(&title, &aliases, "", query) else {
            continue;
        };
        results.push(SearchResult { id, title, subtitle: target, kind: "resource".into(), level });
    }
    results.sort_by_key(|item| item.level);
    Ok(results)
}

fn find_launch_sets_for_unified_search(db: &Connection, query: &str) -> Result<Vec<SearchResult>, String> {
    // 副标题统计可启动的成员（已启用且资源仍存在），与实际启动行为一致。
    let mut statement = db.prepare(
        "SELECT s.id, s.name, (SELECT COUNT(*) FROM launch_set_items i JOIN resources r ON r.id=i.resource_id WHERE i.set_id=s.id AND i.enabled=1) FROM launch_sets s ORDER BY s.is_favorite DESC, s.name COLLATE NOCASE",
    ).map_err(|e| e.to_string())?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?))
    }).map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for row in rows {
        let (id, title, launchable) = row.map_err(|e| e.to_string())?;
        let Some(level) = match_level(&title, "", "", query) else {
            continue;
        };
        results.push(SearchResult {
            id,
            title,
            subtitle: format!("应用组 · {launchable} 项"),
            kind: "launch_set".into(),
            level,
        });
    }
    results.sort_by_key(|item| item.level);
    Ok(results)
}


pub fn find_all(db:&Connection,query:&str)->Result<Vec<SearchResult>,String>{
    let query=query.trim();if query.is_empty(){return Ok(vec![])}
    let escaped=query.replace('\\',"\\\\").replace('%',"\\%").replace('_',"\\_");
    let pattern=format!("%{escaped}%");let prefix=format!("{escaped}%");
    let mut results=find_resources_for_unified_search(db,query)?;
    results.extend(find_launch_sets_for_unified_search(db, query)?);
    for (table,kind,column) in [("notes","note","content"),("stickies","sticky","content"),("countdowns","countdown","description")] {
        let subtitle=if kind=="countdown"{"target_date || ' · ' || COALESCE(description,'')"}else{"content"};
        let sql=format!("SELECT id,title,{subtitle} FROM {table} WHERE title LIKE ?1 ESCAPE '\\' OR COALESCE({column},'') LIKE ?1 ESCAPE '\\' ORDER BY lower(title)=lower(?2) DESC,lower(title) LIKE lower(?3) ESCAPE '\\' DESC,updated_at DESC LIMIT 12");
        let mut statement=db.prepare(&sql).map_err(|e|e.to_string())?;
        // 内容（如笔记正文）命中而标题无字面匹配的按等级 3 处理，排在标题命中之后。
        let rows=statement.query_map(rusqlite::params![pattern,query,prefix],|r|{
            let id:String=r.get(0)?;
            let title:String=r.get(1)?;
            let body:String=r.get(2)?;
            let level=match_level(&title,"","",query).unwrap_or(3);
            Ok(SearchResult{id,title,subtitle:excerpt(&body,query),kind:kind.into(),level})
        }).map_err(|e|e.to_string())?;
        results.extend(rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?);
    }
    rank(&mut results, query);
    Ok(results)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_phonetic_keys_follow_name_and_alias_edits() {
        assert!(matches("计算器", "算术", "", "jsq"));
        assert!(matches("计算器", "算术", "", "suan"));
        assert!(!matches("笔记", "记录", "", "jsq"));
        assert!(matches("笔记", "记录", "", "biji"));
    }
    #[test]
    fn match_level_orders_name_alias_pinyin_and_path() {
        assert_eq!(match_level("旅行", "", "", "旅行"), Some(0));
        assert_eq!(match_level("旅行清单", "", "", "旅行"), Some(1));
        assert_eq!(match_level("假期旅行计划", "", "", "旅行"), Some(2));
        assert_eq!(match_level("工具", "旅行 travel", "", "travel"), Some(3));
        assert_eq!(match_level("工具", "旅行 travel", "", "trave"), Some(3));
        assert_eq!(match_level("计算器", "", "", "jsq"), Some(4));
        assert_eq!(match_level("笔记", "", "C:/tools/笔记.txt", "tools"), Some(5));
        assert_eq!(match_level("笔记", "", "", "zzz"), None);
        // 空查询视为匹配；大小写不敏感。
        assert_eq!(match_level("任意", "", "", "  "), Some(2));
        assert_eq!(match_level("Notes", "", "", "notes"), Some(0));
    }
    #[test]
    fn unified_search_orders_levels_and_keeps_ties() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        let seed = |id: &str, name: &str, target: &str, aliases: &str| {
            db.execute(
                "INSERT INTO resources(id,name,kind,target,aliases,created_at,updated_at) VALUES(?1,?2,'app',?3,?4,'t','t')",
                rusqlite::params![id, name, target, aliases],
            )
            .unwrap();
        };
        seed("r-exact", "旅行", "C:/a.exe", "");
        seed("r-prefix", "旅行助手", "C:/b.exe", "");
        seed("r-contains", "假期旅行计划", "C:/c.exe", "");
        seed("r-alias", "行程工具", "C:/d.exe", "旅行 travel");
        seed("r-path", "杂物箱", "C:/旅行/目录", "");
        db.execute("INSERT INTO notes(id,title,content,created_at,updated_at) VALUES('n1','旅行','正文','t','t')", []).unwrap();
        let titles: Vec<String> = find_all(&db, "旅行")
            .unwrap()
            .into_iter()
            .map(|item| item.title)
            .collect();
        // 等级 0：资源与笔记的名称完全匹配（保持资源在先的稳定顺序）；随后前缀、包含、别名。
        // 路径命中（杂物箱）在统一搜索中不出现：统一搜索不扩大路径匹配范围。
        assert_eq!(
            titles,
            vec!["旅行", "旅行", "旅行助手", "假期旅行计划", "行程工具"]
        );
    }
    #[test]
    fn find_all_over_1000_resources_stays_fast_and_correct() {
        // 性能基线：1000 条资源下的统一搜索耗时（后端部分）。
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        for i in 0..1000 {
            db.execute(
                "INSERT INTO resources(id,name,kind,target,aliases,created_at,updated_at) VALUES(?1,?2,'app',?3,'','t','t')",
                rusqlite::params![format!("r-{i}"), format!("测试应用 {i:04}"), format!("C:/nonexistent/app-{i}.exe")],
            ).unwrap();
        }
        let mut samples = Vec::new();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let results = find_all(&db, "测试应用 0001").unwrap();
            let elapsed = start.elapsed();
            assert!(results.iter().any(|item| item.title == "测试应用 0001"));
            samples.push(elapsed);
        }
        let mut sorted = samples.clone();
        sorted.sort();
        eprintln!("lumo-bench find_all(1000 resources, debug): samples={samples:?}, median={:?}", sorted[2]);
        assert!(sorted[2].as_millis() < 200, "统一搜索耗时中位数超出回归阈值：{:?}", sorted[2]);
    }
    #[test] fn unified_search_contains_stickies_and_literal_patterns(){
        let db=crate::db::open(std::path::Path::new(":memory:")).unwrap();
        db.execute("INSERT INTO stickies(id,title,content,created_at,updated_at) VALUES('s','旅行清单','买票','now','now')",[]).unwrap();
        db.execute("INSERT INTO notes(id,title,content,created_at,updated_at) VALUES('n','旅行','100% 完成','now','now')",[]).unwrap();
        let result=find_all(&db,"旅行").unwrap();assert_eq!(result[0].title,"旅行");assert!(result.iter().any(|item|item.kind=="sticky"));
        assert_eq!(find_all(&db,"%").unwrap().len(),1);
        assert!(find_all(&db,"   ").unwrap().is_empty());
    }
    #[test] fn unified_search_matches_launch_sets_by_name_and_pinyin(){
        let db=crate::db::open(std::path::Path::new(":memory:")).unwrap();
        db.execute("INSERT INTO resources(id,name,kind,target,created_at,updated_at) VALUES('r1','编辑器','app','C:/e.exe','t','t')",[]).unwrap();
        db.execute("INSERT INTO launch_sets(id,name,description,created_at,updated_at) VALUES('set-1','开始工作','','t','t')",[]).unwrap();
        db.execute("INSERT INTO launch_set_items(id,set_id,resource_id,name_snapshot,sort_order,enabled) VALUES('i1','set-1','r1','编辑器',0,1)",[]).unwrap();
        db.execute("INSERT INTO launch_set_items(id,set_id,resource_id,name_snapshot,sort_order,enabled) VALUES('i2','set-1',NULL,'已移除',1,1)",[]).unwrap();
        let by_name=find_all(&db,"开始").unwrap();
        let found=by_name.iter().find(|item|item.kind=="launch_set").expect("应用组应出现在统一搜索中");
        assert_eq!(found.id,"set-1");
        // 副标题只统计可启动的成员（已启用且有效）。
        assert_eq!(found.subtitle,"应用组 · 1 项");
        assert!(find_all(&db,"ksgz").unwrap().iter().any(|item|item.kind=="launch_set"),"拼音首字母应能匹配应用组");
        assert!(find_all(&db,"gongzuo").unwrap().iter().any(|item|item.kind=="launch_set"),"全拼应能匹配应用组");
    }
}

#[tauri::command]
pub fn search_resources(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResult>, String> {
    let conn = state.db.lock().map_err(|_| "数据库不可用")?;
    find_resources(&conn, &query)
}
