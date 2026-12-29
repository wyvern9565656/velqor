use crate::model::{
    canonical_track_id, AppSettings, Track, UserPlaylist, DEFAULT_ACCENT, DEFAULT_BACKGROUND,
    THEME_VERSION,
};
use std::fs;
use std::path::{Path, PathBuf};

pub fn config_dir() -> PathBuf {
    let mut p = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("velqor");
    let _ = fs::create_dir_all(&p);
    secure_dir(&p);
    p
}

/// Deixa a pasta acessível só ao dono (0700). Sem efeito fora de Unix.
pub(crate) fn secure_dir(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    let _ = path;
}

/// Grava o arquivo já criado com permissão 0600 (só o dono lê), sem janela em que
/// ele exista legível por outros usuários. Para qualquer coisa sensível (cookies).
pub(crate) fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        // Arquivo que já existia mantém o modo antigo: força 0600.
        let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
        file.write_all(data)
    }
    #[cfg(not(unix))]
    {
        fs::write(path, data)
    }
}

/// Quantas versões antigas de cada arquivo ficam guardadas (`*.bak1`..`*.bak3`).
const BACKUPS: usize = 3;

/// `settings.json` → `settings.json.bak1` (anexa, não troca a extensão).
fn backup_path(path: &Path, n: usize) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".bak{n}"));
    path.with_file_name(name)
}

/// Empurra as versões antigas uma casa adiante e guarda o arquivo atual como
/// `bak1`. Feito com cópia: se a gravação nova falhar, o original continua lá.
fn rotate_backups(path: &Path) {
    if !path.is_file() {
        return;
    }
    let _ = fs::remove_file(backup_path(path, BACKUPS));
    for n in (1..BACKUPS).rev() {
        let _ = fs::rename(backup_path(path, n), backup_path(path, n + 1));
    }
    let _ = fs::copy(path, backup_path(path, 1));
}

/// Grava o JSON de forma atômica: escreve num arquivo temporário ao lado e
/// renomeia por cima. Uma queda no meio da escrita não deixa o original pela
/// metade, e o erro, quando acontece, vai para o stderr em vez de sumir.
pub(crate) fn write_json<T: serde::Serialize>(path: &Path, value: &T) {
    let json = match serde_json::to_string_pretty(value) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("velqor: não consegui serializar {}: {e}", path.display());
            return;
        }
    };
    rotate_backups(path);
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = fs::write(&tmp, json) {
        eprintln!("velqor: falha ao gravar {}: {e}", path.display());
        return;
    }
    if let Err(e) = fs::rename(&tmp, path) {
        eprintln!("velqor: falha ao gravar {}: {e}", path.display());
        let _ = fs::remove_file(&tmp);
    }
}

/// Leitura sem recuperação: arquivo ausente ou inválido dá `None` em silêncio.
fn read_json_at<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(&text).ok()
}

/// Lê e desserializa. Se o arquivo existe mas está corrompido, guarda uma
/// cópia ao lado (`.json.corrupt`) e tenta as versões de backup da mais nova
/// para a mais antiga, em vez de perder tudo e voltar ao padrão.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    if let Ok(text) = fs::read_to_string(path) {
        match serde_json::from_str::<T>(&text) {
            Ok(v) => return Some(v),
            Err(e) => {
                eprintln!(
                    "velqor: {} corrompido ({e}); guardando cópia em {}",
                    path.display(),
                    path.with_extension("json.corrupt").display()
                );
                let _ = fs::write(path.with_extension("json.corrupt"), text);
            }
        }
    }
    for n in 1..=BACKUPS {
        let bak = backup_path(path, n);
        if let Some(value) = read_json_at(&bak) {
            eprintln!("velqor: {} recuperado de {}", path.display(), bak.display());
            return Some(value);
        }
    }
    None
}

pub fn load_settings() -> AppSettings {
    let path = config_dir().join("settings.json");
    if let Some(mut st) = read_json::<AppSettings>(&path) {
        if st.theme_version < THEME_VERSION {
            // One-time migration to the new dark/green reference theme.
            st.accent = DEFAULT_ACCENT;
            st.background = DEFAULT_BACKGROUND;
            st.theme_version = THEME_VERSION;
            save_settings(&st);
        }
        // Ids antigos de arquivos locais dependiam da ordem da varredura.
        for id in &mut st.liked {
            *id = canonical_track_id(id);
        }
        st.liked.dedup();
        return st;
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) {
    write_json(&config_dir().join("settings.json"), settings);
}

pub fn load_history() -> Vec<Track> {
    let path = config_dir().join("history.json");
    if let Some(mut tracks) = read_json::<Vec<Track>>(&path) {
        canonicalize_ids(&mut tracks);
        for t in &mut tracks {
            crate::ytmusic::fill_cached_duration(t);
        }
        return tracks;
    }
    Vec::new()
}

/// Mantém só a primeira ocorrência de cada id (ids antigos podiam colidir
/// depois da conversão para o formato estável).
fn canonicalize_ids(tracks: &mut Vec<Track>) {
    let mut seen = std::collections::HashSet::new();
    for t in tracks.iter_mut() {
        t.id = canonical_track_id(&t.id);
    }
    tracks.retain(|t| seen.insert(t.id.clone()));
}

pub fn save_history(tracks: &[Track]) {
    write_json(&config_dir().join("history.json"), &tracks);
}

/// Curtidas do YouTube Music guardadas da última sincronização, para a página
/// Curtidas abrir preenchida antes da resposta da conta.
pub fn load_liked_tracks() -> Vec<Track> {
    read_json::<Vec<Track>>(&config_dir().join("liked.json")).unwrap_or_default()
}

pub fn save_liked_tracks(tracks: &[Track]) {
    write_json(&config_dir().join("liked.json"), &tracks);
}

pub fn load_playlists() -> Vec<UserPlaylist> {
    let path = config_dir().join("playlists.json");
    if let Some(mut list) = read_json::<Vec<UserPlaylist>>(&path) {
        for pl in &mut list {
            canonicalize_ids(&mut pl.tracks);
            for t in &mut pl.tracks {
                crate::ytmusic::fill_cached_duration(t);
            }
        }
        return list;
    }
    Vec::new()
}

pub fn save_playlists(playlists: &[UserPlaylist]) {
    write_json(&config_dir().join("playlists.json"), &playlists);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!("velqor-storage-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar pasta temporária");
        dir
    }

    #[test]
    fn grava_e_le_de_volta() {
        let path = temp_dir("roundtrip").join("dados.json");
        write_json(&path, &vec![1u32, 2, 3]);
        assert_eq!(read_json::<Vec<u32>>(&path), Some(vec![1, 2, 3]));
    }

    #[test]
    fn gravar_nao_deixa_temporario_para_tras() {
        let dir = temp_dir("atômico");
        let path = dir.join("dados.json");
        write_json(&path, &1u32);
        write_json(&path, &2u32);
        assert!(!dir.join("dados.json.tmp").exists());
        assert_eq!(read_json::<u32>(&path), Some(2));
    }

    #[test]
    fn arquivo_corrompido_volta_para_o_backup() {
        let dir = temp_dir("corrompido");
        let path = dir.join("settings.json");
        write_json(&path, &vec!["primeira".to_string()]);
        write_json(&path, &vec!["segunda".to_string()]);
        fs::write(&path, "{ isto nao e json").unwrap();

        assert_eq!(
            read_json::<Vec<String>>(&path),
            Some(vec!["primeira".to_string()]),
            "deve recuperar a última versão válida do backup"
        );
        assert!(dir.join("settings.json.corrupt").exists());
    }

    #[test]
    fn mantem_tres_backups_rotativos() {
        let dir = temp_dir("rotação");
        let path = dir.join("history.json");
        for i in 0..5u32 {
            write_json(&path, &i);
        }
        assert_eq!(read_json::<u32>(&backup_path(&path, 1)), Some(3));
        assert_eq!(read_json::<u32>(&backup_path(&path, 3)), Some(1));
        assert!(!backup_path(&path, 4).exists(), "rotação limitada a três");
    }

    #[test]
    fn arquivo_ausente_sem_backup_da_none() {
        let path = temp_dir("ausente").join("nada.json");
        assert_eq!(read_json::<Vec<u32>>(&path), None);
    }

    #[cfg(unix)]
    #[test]
    fn gravacao_privada_fica_so_para_o_dono() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("privado");
        let path = dir.join("cookies.txt");
        write_private(&path, b"SID=segredo").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"SID=segredo");
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn gravacao_privada_aperta_arquivo_que_ja_existia() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("privado-existente");
        let path = dir.join("cookies.txt");
        fs::write(&path, "velho").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, b"novo").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read(&path).unwrap(), b"novo");
    }

    #[cfg(unix)]
    #[test]
    fn pasta_segura_fica_0700() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("pasta-segura");
        secure_dir(&dir);
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    }
}
