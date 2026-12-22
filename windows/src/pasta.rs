//! Onde está o jogo: o ViceHook não diz, e cada programa que abre o jogo o deixa num lugar.
//! O jeito é o do Kerosene (MIT): os arquivos que o próprio jogo tem abertos mostram a pasta dele.

use std::ffi::c_void;
use std::path::PathBuf;

use crate::vicehook as vh;

const DISK: u32 = 1;
const HIGHEST_HANDLE: usize = 0x20000;

/// A pasta acima de `\data\`, ou a do próprio arquivo. Peças do Windows não contam.
pub fn root(file: &str) -> Option<PathBuf> {
    let file = match file.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => file.strip_prefix(r"\\?\").unwrap_or(file).to_owned(),
    };
    let low = file.to_ascii_lowercase();
    if low.contains(r"\windows\") || low.contains(r"\programdata\") {
        return None;
    }
    let end = low.rfind(r"\data\").or_else(|| low.rfind('\\'))?;
    Some(file[..end].into()).filter(|p: &PathBuf| !p.as_os_str().is_empty())
}

/// Lugares prováveis; quem procura as fotos fica com o maior arquivo entre todos.
pub fn places() -> Vec<PathBuf> {
    let mut name = vec![0u16; 4096];
    let mut found: Vec<PathBuf> = (4..HIGHEST_HANDLE)
        .step_by(4)
        .filter_map(|h| {
            let h = h as *mut c_void;
            // SAFETY: perguntar por um número que não é de arquivo só devolve erro.
            let n = unsafe {
                if vh::GetFileType(h) != DISK {
                    return None;
                }
                vh::GetFinalPathNameByHandleW(h, name.as_mut_ptr(), name.len() as u32, 0) as usize
            };
            root(&String::from_utf16_lossy(name.get(..n).filter(|t| !t.is_empty())?))
        })
        .collect();
    let program = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
    found.extend(program.into_iter().chain(std::env::current_dir().ok()));
    found.sort();
    found.dedup();
    found
}
