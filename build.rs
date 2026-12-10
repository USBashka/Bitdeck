use std::{env, fs, path::PathBuf, process::Command};

const GROUP_ICON_ID: u16 = 101;

fn resource(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    // All resource names are ordinals, so each Win32 .res header is 32 bytes.
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, id] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // data version
    out.extend_from_slice(&(if kind == 0 { 0u16 } else { 0x1030 }).to_le_bytes());
    out.extend_from_slice(&[0; 10]); // neutral language, version and characteristics
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn main() {
    println!("cargo:rerun-if-changed=assets/bitdeck.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = fs::read("assets/bitdeck.ico").expect("read Bitdeck icon");
    assert_eq!(ico[..4], [0, 0, 1, 0], "invalid ICO");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = ico[..6].to_vec();
    let mut res = Vec::new();
    resource(&mut res, 0, 0, &[]);
    for (number, entry) in ico[6..6 + count * 16].chunks_exact(16).enumerate() {
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let id = (number + 1) as u16;
        resource(&mut res, 3, id, &ico[offset..offset + length]);
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut res, 14, GROUP_ICON_ID, &group);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("bitdeck.res");
    fs::write(&path, res).expect("write Windows resources");
    let object = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rerun-if-env-changed=WINDRES");
        let object = path.with_extension("o");
        let tool = env::var_os("WINDRES").unwrap_or_else(|| "windres".into());
        let status = Command::new(tool)
            .args(["-J", "res", "-O", "coff", "-i"])
            .arg(&path)
            .arg("-o")
            .arg(&object)
            .status()
            .expect("run GNU windres");
        assert!(status.success(), "windres failed");
        object
    } else {
        path
    };
    println!("cargo:rustc-link-arg-bin=Bitdeck={}", object.display());
}
