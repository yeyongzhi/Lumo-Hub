use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use std::{env, fs, path::Path};

fn verify() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().collect();
    if args.len() != 4 {
        return Err("用法: verify-update <tauri.conf.json> <安装包> <签名文件>".into());
    }
    let config: serde_json::Value = serde_json::from_slice(&fs::read(&args[1])?)?;
    let encoded_key = config["plugins"]["updater"]["pubkey"]
        .as_str().ok_or("更新公钥不存在")?;
    let signature = fs::read_to_string(&args[3])?;
    let key_text = String::from_utf8(STANDARD.decode(encoded_key.trim())?)?;
    let signature_text = String::from_utf8(STANDARD.decode(signature.trim())?)?;
    let key = PublicKey::decode(&key_text)?;
    let signature = Signature::decode(&signature_text)?;
    let data = fs::read(Path::new(&args[2]))?;
    key.verify(&data, &signature, true)?;
    println!("更新安装包签名验证通过");
    Ok(())
}

fn main() {
    if let Err(error) = verify() {
        eprintln!("更新安装包验证失败：{error}");
        std::process::exit(1);
    }
}
