mod save_file;

use tauri::path::BaseDirectory;
use tauri::Manager;

#[derive(serde::Serialize)]
struct WorldInfo {
    path: String,
    folder_name: String,
    steam_id: String,
    world_name: String,
    last_modified: u64,
}

#[derive(serde::Serialize)]
struct PlayerInfo {
    guid: String,
    nickname: String,
    file_name: String,
}

#[derive(serde::Deserialize, Clone)]
struct PlayerMapping {
    source_guid: String,
    target_guid: String,
    action: String, // "remap", "duplicate", "keep", "delete"
}

#[derive(serde::Serialize)]
struct ScanResult {
    temp_world_path: String,
    players: Vec<PlayerInfo>,
}

fn to_nodash(guid: &str) -> String {
    guid.replace("-", "").to_lowercase()
}

fn to_dash(guid: &str) -> String {
    let clean = guid.replace("-", "").to_lowercase();
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        guid.to_string()
    }
}

fn find_string_value_in_prop(value: &serde_json::Value) -> Option<String> {
    if let serde_json::Value::Object(map) = value {
        if let Some(serde_json::Value::String(s)) = map.get("value") {
            return Some(s.clone());
        }
        for val in map.values() {
            if let Some(s) = find_string_value_in_prop(val) {
                return Some(s);
            }
        }
    }
    None
}

fn find_world_name(value: &serde_json::Value) -> Option<String> {
    if let serde_json::Value::Object(map) = value {
        if let Some(world_name_prop) = map.get("WorldName") {
            if let Some(val) = find_string_value_in_prop(world_name_prop) {
                return Some(val);
            }
        }
        for val in map.values() {
            if let Some(name) = find_world_name(val) {
                return Some(name);
            }
        }
    } else if let serde_json::Value::Array(arr) = value {
        for val in arr {
            if let Some(name) = find_world_name(val) {
                return Some(name);
            }
        }
    }
    None
}

fn find_nickname(value: &serde_json::Value) -> Option<String> {
    if let serde_json::Value::Object(map) = value {
        if let Some(nickname_prop) = map.get("NickName") {
            if let Some(val) = find_string_value_in_prop(nickname_prop) {
                return Some(val);
            }
        }
        for val in map.values() {
            if let Some(nick) = find_nickname(val) {
                return Some(nick);
            }
        }
    } else if let serde_json::Value::Array(arr) = value {
        for val in arr {
            if let Some(nick) = find_nickname(val) {
                return Some(nick);
            }
        }
    }
    None
}

fn gvas_to_json(uesave_path: &std::path::Path, gvas_bytes: &[u8]) -> Result<String, String> {
    let temp_dir = std::env::temp_dir();
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    
    let input_path = temp_dir.join(format!("uesave_input_{}.sav", timestamp));
    let output_path = temp_dir.join(format!("uesave_output_{}.json", timestamp));
    
    std::fs::write(&input_path, gvas_bytes)
        .map_err(|e| format!("Failed to write temp GVAS file: {}", e))?;
        
    let output = std::process::Command::new(uesave_path)
        .arg("to-json")
        .arg("-p")
        .arg("palworld")
        .arg("-i")
        .arg(&input_path)
        .arg("-o")
        .arg(&output_path)
        .output()
        .map_err(|e| format!("Failed to execute uesave to-json: {}", e))?;
        
    let _ = std::fs::remove_file(&input_path);
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&output_path);
        return Err(format!("uesave failed: {}", stderr));
    }
    
    let json_str = std::fs::read_to_string(&output_path)
        .map_err(|e| format!("Failed to read parsed JSON file: {}", e))?;
        
    let _ = std::fs::remove_file(&output_path);
    Ok(json_str)
}

fn json_to_gvas(uesave_path: &std::path::Path, json_str: &str) -> Result<Vec<u8>, String> {
    let temp_dir = std::env::temp_dir();
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
        
    let input_path = temp_dir.join(format!("uesave_input_{}.json", timestamp));
    let output_path = temp_dir.join(format!("uesave_output_{}.sav", timestamp));
    
    std::fs::write(&input_path, json_str)
        .map_err(|e| format!("Failed to write temp JSON file: {}", e))?;
        
    let output = std::process::Command::new(uesave_path)
        .arg("from-json")
        .arg("-i")
        .arg(&input_path)
        .arg("-o")
        .arg(&output_path)
        .output()
        .map_err(|e| format!("Failed to execute uesave from-json: {}", e))?;
        
    let _ = std::fs::remove_file(&input_path);
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&output_path);
        return Err(format!("uesave from-json failed: {}", stderr));
    }
    
    let gvas_bytes = std::fs::read(&output_path)
        .map_err(|e| format!("Failed to read converted GVAS file: {}", e))?;
        
    let _ = std::fs::remove_file(&output_path);
    Ok(gvas_bytes)
}

fn find_guid_in_prop(value: &serde_json::Value) -> Option<String> {
    if let serde_json::Value::Object(map) = value {
        if let Some(val) = map.get("value") {
            if let serde_json::Value::String(s) = val {
                return Some(s.clone());
            } else if let serde_json::Value::Object(v_map) = val {
                if let Some(serde_json::Value::String(g)) = v_map.get("Guid") {
                    return Some(g.clone());
                }
            }
        }
    }
    None
}

fn set_guid_in_prop(value: &mut serde_json::Value, new_guid: &str) {
    if let serde_json::Value::Object(map) = value {
        if let Some(val) = map.get_mut("value") {
            if let serde_json::Value::String(s) = val {
                *s = new_guid.to_string();
            } else if let serde_json::Value::Object(v_map) = val {
                if let Some(serde_json::Value::String(g)) = v_map.get_mut("Guid") {
                    *g = new_guid.to_string();
                }
            }
        }
    }
}

fn duplicate_character_in_json(value: &mut serde_json::Value, src_guid: &str, tgt_guid: &str) -> bool {
    let src_dash = to_dash(src_guid);
    let tgt_dash = to_dash(tgt_guid);
    
    if let serde_json::Value::Array(arr) = value {
        let is_char_map = arr.iter().any(|item| {
            if let serde_json::Value::Object(map) = item {
                if let Some(key) = map.get("key") {
                    if let serde_json::Value::Object(key_map) = key {
                        return key_map.contains_key("PlayerUId") && key_map.contains_key("InstanceId");
                    }
                }
            }
            false
        });
        
        if is_char_map {
            let mut to_add = Vec::new();
            for item in arr.iter() {
                if let Some(key) = item.get("key") {
                    if let Some(player_uid_prop) = key.get("PlayerUId") {
                        if let Some(uid_str) = find_guid_in_prop(player_uid_prop) {
                            if uid_str.to_lowercase() == src_dash.to_lowercase() {
                                let mut cloned = item.clone();
                                if let Some(k) = cloned.get_mut("key") {
                                    if let Some(p_uid) = k.get_mut("PlayerUId") {
                                        set_guid_in_prop(p_uid, &tgt_dash);
                                    }
                                    if let Some(inst_id) = k.get_mut("InstanceId") {
                                        let new_instance_id = uuid::Uuid::new_v4().to_string();
                                        set_guid_in_prop(inst_id, &new_instance_id);
                                    }
                                }
                                to_add.push(cloned);
                            }
                        }
                    }
                }
            }
            if !to_add.is_empty() {
                arr.extend(to_add);
                return true;
            }
        }
        
        for item in arr.iter_mut() {
            if duplicate_character_in_json(item, src_guid, tgt_guid) {
                return true;
            }
        }
    } else if let serde_json::Value::Object(map) = value {
        for val in map.values_mut() {
            if duplicate_character_in_json(val, src_guid, tgt_guid) {
                return true;
            }
        }
    }
    false
}

fn duplicate_group_member_in_json(value: &mut serde_json::Value, src_guid: &str, tgt_guid: &str) {
    let src_dash = to_dash(src_guid);
    let tgt_dash = to_dash(tgt_guid);
    
    if let serde_json::Value::Array(arr) = value {
        let is_member_arr = arr.iter().any(|item| {
            if let serde_json::Value::Object(map) = item {
                return map.contains_key("player_uid");
            }
            false
        });
        
        if is_member_arr {
            let mut to_add = Vec::new();
            for item in arr.iter() {
                if let Some(serde_json::Value::String(p_uid)) = item.get("player_uid") {
                    if p_uid.to_lowercase() == src_dash.to_lowercase() {
                        let mut cloned = item.clone();
                        cloned["player_uid"] = serde_json::Value::String(tgt_dash.clone());
                        to_add.push(cloned);
                    }
                }
            }
            arr.extend(to_add);
        } else {
            for item in arr.iter_mut() {
                duplicate_group_member_in_json(item, src_guid, tgt_guid);
            }
        }
    } else if let serde_json::Value::Object(map) = value {
        for val in map.values_mut() {
            duplicate_group_member_in_json(val, src_guid, tgt_guid);
        }
    }
}

fn remap_guids_in_json(json_content: &str, mappings: &[PlayerMapping]) -> String {
    let mut content = json_content.to_string();
    
    for (idx, m) in mappings.iter().enumerate() {
        if m.action == "delete" || m.action == "duplicate" {
            continue;
        }
        let src_dash = to_dash(&m.source_guid);
        let src_nodash = to_nodash(&m.source_guid);
        
        let temp_dash = format!("__TEMP_DASH_{}__", idx);
        let temp_nodash = format!("__TEMP_NODASH_{}__", idx);
        
        content = content.replace(&src_dash, &temp_dash);
        content = content.replace(&src_dash.to_uppercase(), &temp_dash);
        content = content.replace(&src_nodash, &temp_nodash);
        content = content.replace(&src_nodash.to_uppercase(), &temp_nodash);
    }
    
    for (idx, m) in mappings.iter().enumerate() {
        if m.action == "delete" || m.action == "duplicate" {
            continue;
        }
        let tgt_dash = to_dash(&m.target_guid);
        let tgt_nodash = to_nodash(&m.target_guid);
        
        let temp_dash = format!("__TEMP_DASH_{}__", idx);
        let temp_nodash = format!("__TEMP_NODASH_{}__", idx);
        
        content = content.replace(&temp_dash, &tgt_dash);
        content = content.replace(&temp_nodash, &tgt_nodash);
    }
    
    content
}

#[tauri::command]
fn detect_saves(app: tauri::AppHandle) -> Result<Vec<WorldInfo>, String> {
    let local_app_data = std::env::var("LOCALAPPDATA")
        .map_err(|_| "Failed to find LOCALAPPDATA environment variable".to_string())?;
    
    let save_games_path = std::path::Path::new(&local_app_data)
        .join("Pal")
        .join("Saved")
        .join("SaveGames");
        
    if !save_games_path.exists() {
        return Ok(Vec::new());
    }
    
    let uesave_path = app.path().resolve("resources/uesave.exe", BaseDirectory::Resource)
        .map_err(|e| format!("Failed to resolve uesave resource path: {}", e))?;
        
    let mut worlds = Vec::new();
    
    if let Ok(entries) = std::fs::read_dir(save_games_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let steam_id = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                if steam_id == "0" || steam_id.len() < 3 {
                    continue; // Skip invalid or temp folders
                }
                
                if let Ok(world_entries) = std::fs::read_dir(&path) {
                    for world_entry in world_entries.flatten() {
                        let world_path = world_entry.path();
                        if world_path.is_dir() {
                            let level_sav = world_path.join("Level.sav");
                            let players_dir = world_path.join("Players");
                            
                            if level_sav.exists() && players_dir.is_dir() {
                                let folder_name = world_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                
                                let metadata = std::fs::metadata(&level_sav);
                                let last_modified = metadata
                                    .and_then(|m| m.modified())
                                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)))
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                    
                                let mut world_name = folder_name.clone();
                                let level_meta_sav = world_path.join("LevelMeta.sav");
                                if level_meta_sav.exists() {
                                    if let Ok(meta_bytes) = std::fs::read(&level_meta_sav) {
                                        if let Ok((decompressed, _, _)) = save_file::decompress_sav(&meta_bytes) {
                                            if let Ok(json_str) = gvas_to_json(&uesave_path, &decompressed) {
                                                if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(&json_str) {
                                                    if let Some(name) = find_world_name(&json_val) {
                                                        world_name = name;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                
                                worlds.push(WorldInfo {
                                    path: world_path.to_string_lossy().to_string(),
                                    folder_name,
                                    steam_id: steam_id.clone(),
                                    world_name,
                                    last_modified,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    
    worlds.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
    Ok(worlds)
}

#[tauri::command]
fn export_save(world_path: String, export_zip_path: String) -> Result<(), String> {
    use std::fs::File;
    use std::io::{Read, Write};
    use zip::write::SimpleFileOptions;
    
    let world_dir = std::path::Path::new(&world_path);
    if !world_dir.exists() {
        return Err("Source world directory does not exist".to_string());
    }
    
    let zip_file = File::create(&export_zip_path)
        .map_err(|e| format!("Failed to create zip file: {}", e))?;
        
    let mut zip = zip::ZipWriter::new(zip_file);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o755);
        
    let walkdir = walkdir::WalkDir::new(world_dir);
    let it = walkdir.into_iter();
    
    for entry in it.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = path.strip_prefix(world_dir)
            .map_err(|e| format!("Failed to get relative path: {}", e))?;
            
        let name_str = name.to_string_lossy().replace("\\", "/");
        if name_str.is_empty() {
            continue;
        }
        
        if path.is_dir() {
            zip.add_directory(&name_str, options)
                .map_err(|e| format!("Failed to add directory to zip: {}", e))?;
        } else if path.is_file() {
            zip.start_file(&name_str, options)
                .map_err(|e| format!("Failed to add file to zip: {}", e))?;
            let mut f = File::open(path)
                .map_err(|e| format!("Failed to open file: {}", e))?;
            let mut buffer = Vec::new();
            f.read_to_end(&mut buffer)
                .map_err(|e| format!("Failed to read file: {}", e))?;
            zip.write_all(&buffer)
                .map_err(|e| format!("Failed to write file to zip: {}", e))?;
        }
    }
    
    zip.finish()
        .map_err(|e| format!("Failed to finalize zip file: {}", e))?;
        
    Ok(())
}

#[tauri::command]
fn import_and_scan_zip(app: tauri::AppHandle, zip_path: String) -> Result<ScanResult, String> {
    use std::fs::File;
    
    let zip_file = File::open(&zip_path)
        .map_err(|e| format!("Failed to open zip file: {}", e))?;
        
    let mut archive = zip::ZipArchive::new(zip_file)
        .map_err(|e| format!("Failed to parse zip archive: {}", e))?;
        
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
        
    let temp_dir = std::env::temp_dir()
        .join("palworld_save_rescue")
        .join(format!("import_{}", timestamp));
        
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("Failed to create temp directory: {}", e))?;
        
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)
            .map_err(|e| format!("Failed to read file from zip: {}", e))?;
            
        let outpath = match file.enclosed_name() {
            Some(path) => temp_dir.join(path),
            None => continue,
        };
        
        if file.name().ends_with('/') {
            std::fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create extracted directory: {}", e))?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    std::fs::create_dir_all(p)
                        .map_err(|e| format!("Failed to create extracted parent dir: {}", e))?;
                }
            }
            let mut outfile = File::create(&outpath)
                .map_err(|e| format!("Failed to create extracted file: {}", e))?;
            std::io::copy(&mut file, &mut outfile)
                .map_err(|e| format!("Failed to write extracted file: {}", e))?;
        }
    }
    
    let mut world_folder = None;
    let walk = walkdir::WalkDir::new(&temp_dir);
    for entry in walk.into_iter().flatten() {
        if entry.file_type().is_dir() {
            let path = entry.path();
            if path.to_string_lossy().to_lowercase().contains("backup") {
                continue;
            }
            if path.join("Level.sav").exists() && path.join("Players").is_dir() {
                world_folder = Some(path.to_path_buf());
                break;
            }
        }
    }
    
    let world_folder_path = match world_folder {
        Some(path) => path,
        None => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err("Valid Palworld world save (with Level.sav and Players/) not found in zip".to_string());
        }
    };
    
    let uesave_path = app.path().resolve("resources/uesave.exe", BaseDirectory::Resource)
        .map_err(|e| format!("Failed to resolve uesave resource path: {}", e))?;
        
    let players_dir = world_folder_path.join("Players");
    let mut players = Vec::new();
    
    if let Ok(entries) = std::fs::read_dir(&players_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().map_or(false, |ext| ext == "sav") {
                let file_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let guid = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                
                let mut nickname = guid.clone();
                if let Ok(sav_bytes) = std::fs::read(&path) {
                    if let Ok((decompressed, _, _)) = save_file::decompress_sav(&sav_bytes) {
                        if let Ok(json_str) = gvas_to_json(&uesave_path, &decompressed) {
                            if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(&json_str) {
                                if let Some(nick) = find_nickname(&json_val) {
                                    nickname = nick;
                                }
                            }
                        }
                    }
                }
                
                players.push(PlayerInfo {
                    guid,
                    nickname,
                    file_name,
                });
            }
        }
    }
    
    Ok(ScanResult {
        temp_world_path: world_folder_path.to_string_lossy().to_string(),
        players,
    })
}

#[tauri::command]
fn apply_remap(
    app: tauri::AppHandle,
    temp_world_path: String,
    target_steam_id: String,
    target_world_guid: String,
    mappings: Vec<PlayerMapping>,
    target_save_mode: String, // "overwrite", "create", ou "server_export"
    server_export_path: Option<String>
) -> Result<String, String> {
    let uesave_path = app.path().resolve("resources/uesave.exe", BaseDirectory::Resource)
        .map_err(|e| format!("Failed to resolve uesave resource path: {}", e))?;
        
    let world_dir = std::path::Path::new(&temp_world_path);
    let level_sav_path = world_dir.join("Level.sav");
    
    if !level_sav_path.exists() {
        return Err("Level.sav not found in temporary world folder".to_string());
    }
    
    // --- 1. Process Level.sav ---
    let level_bytes = std::fs::read(&level_sav_path)
        .map_err(|e| format!("Failed to read Level.sav: {}", e))?;
        
    let (mut level_gvas, level_save_type, level_magic) = save_file::decompress_sav(&level_bytes)
        .map_err(|e| format!("Decompression of Level.sav failed: {}", e))?;
        
    let has_duplicates = mappings.iter().any(|m| m.action == "duplicate");

    let modified_level_gvas = if has_duplicates {
        let level_json_str = gvas_to_json(&uesave_path, &level_gvas)
            .map_err(|e| format!("JSON conversion of Level.sav failed: {}", e))?;
            
        let mut level_json: serde_json::Value = serde_json::from_str(&level_json_str)
            .map_err(|e| format!("Failed to parse Level.sav JSON: {}", e))?;
            
        for m in mappings.iter() {
            if m.action == "duplicate" {
                duplicate_character_in_json(&mut level_json, &m.source_guid, &m.target_guid);
                duplicate_group_member_in_json(&mut level_json, &m.source_guid, &m.target_guid);
            }
        }
        
        let final_level_json_str = serde_json::to_string(&level_json)
            .map_err(|e| format!("Failed to serialize modified Level.sav JSON: {}", e))?;
            
        let final_level_json_str = remap_guids_in_json(&final_level_json_str, &mappings);
        
        json_to_gvas(&uesave_path, &final_level_json_str)
            .map_err(|e| format!("GVAS conversion of modified Level.sav failed: {}", e))?
    } else {
        for m in mappings.iter() {
            if (m.action == "remap" || m.action == "keep") && m.source_guid != m.target_guid {
                let _ = replace_bytes_safe(&mut level_gvas, &m.source_guid, &m.target_guid);
            }
        }
        level_gvas
    };
        
    let final_level_bytes = save_file::compress_sav(&modified_level_gvas, level_save_type, &level_magic)
        .map_err(|e| format!("Re-compression of Level.sav failed: {}", e))?;
        
    std::fs::write(&level_sav_path, &final_level_bytes)
        .map_err(|e| format!("Failed to write modified Level.sav: {}", e))?;
        
    // --- 2. Process Players sav files ---
    let players_dir = world_dir.join("Players");
    
    let mut files_to_delete = Vec::new();
    
    for m in mappings.iter() {
        let src_file_name = format!("{}.sav", to_nodash(&m.source_guid));
        let src_sav_path = players_dir.join(&src_file_name);
        
        if m.action == "delete" {
            if src_sav_path.exists() {
                let _ = std::fs::remove_file(&src_sav_path);
            }
            continue;
        }
        
        if !src_sav_path.exists() {
            continue;
        }
        
        let p_bytes = std::fs::read(&src_sav_path)
            .map_err(|e| format!("Failed to read player save ({}): {}", src_file_name, e))?;
        let (mut p_gvas, p_save_type, p_magic) = save_file::decompress_sav(&p_bytes)
            .map_err(|e| format!("Decompression of player save failed: {}", e))?;
            
        let _ = replace_bytes_safe(&mut p_gvas, &m.source_guid, &m.target_guid);
        
        let p_final_bytes = save_file::compress_sav(&p_gvas, p_save_type, &p_magic)
            .map_err(|e| format!("Re-compression of player save failed: {}", e))?;
            
        let tgt_file_name = format!("{}.sav", to_nodash(&m.target_guid));
        let tgt_sav_path = players_dir.join(&tgt_file_name);
        
        std::fs::write(&tgt_sav_path, &p_final_bytes)
            .map_err(|e| format!("Failed to write player save ({}): {}", tgt_file_name, e))?;
            
        if m.action == "remap" && m.source_guid != m.target_guid {
            files_to_delete.push(src_sav_path);
        }
    }
    
    for path in files_to_delete {
        if path.exists() {
            let file_stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let is_target = mappings.iter().any(|m| to_nodash(&m.target_guid) == file_stem);
            if !is_target {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    
    // --- 3. Deploy Save Folder ---
    let destination_dir = if target_save_mode == "server_export" {
        let export_root = server_export_path.ok_or_else(|| "Export path is required for server export mode".to_string())?;
        let export_root_path = std::path::Path::new(&export_root);
        export_root_path.join(&target_world_guid)
    } else {
        let local_app_data = std::env::var("LOCALAPPDATA")
            .map_err(|_| "Failed to find LOCALAPPDATA environment variable".to_string())?;
        std::path::Path::new(&local_app_data)
            .join("Pal")
            .join("Saved")
            .join("SaveGames")
            .join(&target_steam_id)
            .join(&target_world_guid)
    };
    
    if destination_dir.exists() {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let backup_dir = destination_dir.parent().unwrap()
            .join(format!("{}_backup_{}", target_world_guid, timestamp));
        std::fs::rename(&destination_dir, &backup_dir)
            .map_err(|e| format!("Failed to backup existing world save folder: {}", e))?;
    } else if let Some(p) = destination_dir.parent() {
        std::fs::create_dir_all(p)
            .map_err(|e| format!("Failed to create destination directory: {}", e))?;
    }
    
    copy_dir_all(world_dir, &destination_dir)
        .map_err(|e| format!("Failed to copy world folder to final destination: {}", e))?;
        
    if let Some(parent) = world_dir.parent() {
        let _ = std::fs::remove_dir_all(parent);
    }
    
    Ok(destination_dir.to_string_lossy().to_string())
}

fn copy_dir_all(src: impl AsRef<std::path::Path>, dst: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    std::fs::create_dir_all(&dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[tauri::command]
fn pick_file(title: String, filter_name: String, filter_exts: Vec<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title(&title);
    let exts_refs: Vec<&str> = filter_exts.iter().map(|s| s.as_str()).collect();
    if !filter_exts.is_empty() {
        dialog = dialog.add_filter(&filter_name, &exts_refs);
    }
    dialog.pick_file().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn save_file_dialog(title: String, default_name: String, filter_name: String, filter_exts: Vec<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(&title)
        .set_file_name(&default_name);
    let exts_refs: Vec<&str> = filter_exts.iter().map(|s| s.as_str()).collect();
    if !filter_exts.is_empty() {
        dialog = dialog.add_filter(&filter_name, &exts_refs);
    }
    dialog.save_file().map(|p| p.to_string_lossy().to_string())
}

fn guid_to_bytes(guid_str: &str) -> Result<[u8; 16], String> {
    let clean = guid_str.replace('-', "");
    if clean.len() != 32 {
        return Err(format!("Invalid GUID length: {}", guid_str));
    }
    let u1 = u32::from_str_radix(&clean[0..8], 16)
        .map_err(|e| format!("Invalid GUID part 1: {}", e))?;
    let u2 = u32::from_str_radix(&clean[8..16], 16)
        .map_err(|e| format!("Invalid GUID part 2: {}", e))?;
    let u3 = u32::from_str_radix(&clean[16..24], 16)
        .map_err(|e| format!("Invalid GUID part 3: {}", e))?;
    let u4 = u32::from_str_radix(&clean[24..32], 16)
        .map_err(|e| format!("Invalid GUID part 4: {}", e))?;

    let mut bytes = [0u8; 16];
    bytes[0..4].copy_from_slice(&u1.to_le_bytes());
    bytes[4..8].copy_from_slice(&u2.to_le_bytes());
    bytes[8..12].copy_from_slice(&u3.to_le_bytes());
    bytes[12..16].copy_from_slice(&u4.to_le_bytes());
    Ok(bytes)
}

fn replace_bytes_safe(data: &mut Vec<u8>, from_guid: &str, to_guid: &str) -> Result<(), String> {
    let from_b = guid_to_bytes(from_guid)?;
    let to_b = guid_to_bytes(to_guid)?;
    if from_b == to_b || data.len() < 16 {
        return Ok(());
    }

    let is_coop_host = from_guid.replace('-', "").trim_start_matches('0') == "1";

    let len = 16;
    let mut i = 0;
    while i <= data.len().saturating_sub(len) {
        if &data[i..i + len] == from_b {
            let mut should_replace = true;
            if is_coop_host {
                // Check preceding 120 bytes for GVAS property context
                let start = if i >= 120 { i - 120 } else { 0 };
                let context = &data[start..i];
                let keywords: [&[u8]; 9] = [
                    b"PlayerUId",
                    b"IndividualId",
                    b"admin_player_uid",
                    b"players",
                    b"CharacterSaveParameterMap",
                    b"Key",
                    b"Value",
                    b"Guid",
                    b"StructProperty",
                ];
                should_replace = keywords.iter().any(|kw| context.windows(kw.len()).any(|w| w == *kw));
            }
            if should_replace {
                data[i..i + len].copy_from_slice(&to_b);
                i += len;
                continue;
            }
        }
        i += 1;
    }
    Ok(())
}

#[tauri::command]
fn pick_directory(title: String) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(&title)
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn steam_id_to_guid(steam_id: String) -> String {
    let clean = steam_id.trim();
    if clean.len() != 17 || !clean.chars().all(|c| c.is_ascii_digit()) {
        return String::new();
    }
    let utf16_bytes: Vec<u8> = clean.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let hash: u64 = cityhasher::hash(&utf16_bytes);
    let low = (hash & 0xFFFFFFFF) as u32;
    let high = (hash >> 32) as u32;
    let ue_hash = low.wrapping_add(high.wrapping_mul(23));
    let full = format!("{:08X}000000000000000000000000", ue_hash);
    format!("{}-{}-{}-{}-{}", &full[0..8], &full[8..12], &full[12..16], &full[16..20], &full[20..32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_steam_id_to_guid() {
        let guid = steam_id_to_guid("76561198292822630".to_string());
        println!("Generated GUID: {}", guid);
        assert_eq!(guid, "4E728D44-0000-0000-0000-000000000000");
    }
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            detect_saves,
            export_save,
            import_and_scan_zip,
            apply_remap,
            pick_file,
            save_file_dialog,
            pick_directory,
            steam_id_to_guid
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

