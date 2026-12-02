//! O ambiente em que o Guia roda: quais drivers de vídeo são carregados e como a memória volta ao sistema.
//!
//! Sem isto, a biblioteca do Vulkan carrega **todos** os drivers instalados (inclusive os de outras placas e o
//! de software, que traz o LLVM inteiro) e o motor gráfico ainda sobe o OpenGL por garantia. Medido em
//! 01/12/2026: um terço da memória e um quarto do tempo de abrir a janela eram disso, sem uso nenhum.
//!
//! Tudo aqui são variáveis de ambiente, e a do alocador só vale se já existir quando o processo nasce. Então,
//! na abertura, o Guia escolhe e se troca por ele mesmo ([`ensure`]): o número do processo não muda, e custa uns
//! 2 ms. O processo dos overlays herda.
//!
//! **Na dúvida, nada muda.** Placa que não se conhece, driver que não está onde devia, ou variável que o
//! jogador já definiu: fica tudo como o sistema faria. O que o Guia definiu não passa para os programas que ele
//! abre ([`scrub`]).

use std::ffi::OsStr;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A marca de que o ambiente já foi preparado, com os nomes do que o Guia definiu. Quem a define antes de abrir
/// o app (`GDE_AMBIENTE=0`) desliga o preparo.
const MARK: &str = "GDE_AMBIENTE";

/// Qual interface gráfica o motor do iced usa.
const BACKEND: &str = "WGPU_BACKEND";
/// Quais drivers a biblioteca do Vulkan carrega, pelo nome do arquivo.
const DRIVERS: &str = "VK_LOADER_DRIVERS_SELECT";
/// Os ajustes do alocador de memória do sistema.
const MALLOC: &str = "GLIBC_TUNABLES";

/// Tudo o que o Guia pode definir.
const OURS: [&str; 3] = [BACKEND, DRIVERS, MALLOC];

/// Com qualquer uma destas, o jogador já escolheu como desenhar.
const CHOSEN: [&str; 7] = [
    BACKEND,
    DRIVERS,
    "ICED_BACKEND",
    "VK_DRIVER_FILES",
    "VK_ICD_FILENAMES",
    "VK_ADD_DRIVER_FILES",
    "VK_LOADER_DRIVERS_DISABLE",
];

/// O mesmo valor de fábrica do sistema, mas **fixo**. De fábrica ele cresce quando o app devolve um bloco
/// grande (a ilustração do ato), e daí em diante os blocos grandes não voltam mais ao sistema.
const GIVE_BACK: &str = "glibc.malloc.trim_threshold=131072";

/// Onde os drivers de Vulkan se registram, além das pastas do `XDG_DATA_DIRS`.
const MANIFESTS: [&str; 4] = ["/etc", "/usr/local/etc", "/usr/share", "/usr/local/share"];

/// Prepara o ambiente e recomeça o Guia dentro dele. Só volta se já estava pronto ou se não deu para recomeçar.
pub fn ensure() {
    if is_set(MARK) {
        return;
    }
    let plan = plan(&cards(Path::new("/sys/class/drm")), &manifests(), is_set);
    let names: Vec<&str> = plan.iter().map(|(name, _)| *name).collect();
    // O caminho de verdade, e não `/proc/self/exe`: é dele que sai o nome do processo.
    let Ok(program) = std::env::current_exe() else { return };
    let mut args = std::env::args_os();
    let mut command = Command::new(program);
    if let Some(name) = args.next() {
        command.arg0(name);
    }
    // Deu certo, não volta. Não deu, o app segue com o ambiente que tem: só gasta mais memória.
    let _ = command.args(args).env(MARK, names.join(",")).envs(plan).exec();
}

/// O que foi preparado, para o `debug.log`.
pub fn summary() -> String {
    let ours = defined(&std::env::var(MARK).unwrap_or_default());
    match std::env::var(DRIVERS) {
        Ok(drivers) if ours.contains(&DRIVERS) => format!("vídeo: só Vulkan, drivers {drivers}"),
        _ => "vídeo: o que o sistema escolher (placa não reconhecida, ou escolha do jogador)".into(),
    }
}

/// Tira o que é do Guia do ambiente de um programa que ele vai abrir.
pub fn scrub(command: &mut Command) {
    for name in defined(&std::env::var(MARK).unwrap_or_default()) {
        command.env_remove(name);
    }
    command.env_remove(MARK);
}

/// Quais variáveis foi o Guia quem definiu, pela marca. O que o jogador definiu não é tirado de ninguém.
fn defined(mark: &str) -> Vec<&'static str> {
    OURS.into_iter().filter(|name| mark.split(',').any(|each| each == *name)).collect()
}

/// Variável vazia conta como definida: é assim que se desliga uma delas.
fn is_set(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// O que definir, e com que valor.
fn plan(
    cards: &[String],
    manifests: &[String],
    is_set: impl Fn(&str) -> bool,
) -> Vec<(&'static str, String)> {
    let mut plan = Vec::new();
    if !CHOSEN.into_iter().any(&is_set) {
        if let Some(drivers) = select(cards, manifests) {
            plan.push((BACKEND, "vulkan".to_owned()));
            plan.push((DRIVERS, drivers));
        }
    }
    if !is_set(MALLOC) {
        plan.push((MALLOC, GIVE_BACK.to_owned()));
    }
    plan
}

/// Como se chamam os arquivos de driver de Vulkan de uma placa, pelo driver do núcleo que cuida dela.
///
/// Só entram os que cuidam de placas em que o PoE 2 roda, porque nelas há Vulkan com certeza. O `radeon` e o
/// `nouveau` ficam de fora: cuidam de placas antigas, em que o arquivo existe e o Vulkan não, e aí o OpenGL é a
/// saída.
fn families(card: &str) -> &'static [&'static str] {
    match card {
        "nvidia" => &["nvidia"],
        // O do Mesa e os da própria AMD.
        "amdgpu" => &["radeon", "amd"],
        "i915" | "xe" => &["intel"],
        _ => &[],
    }
}

/// Os drivers a carregar. `None` se alguma placa é desconhecida ou está sem driver de Vulkan instalado: aí o
/// OpenGL ou o desenho em software podem ser a única saída, e quem escolhe é o sistema.
fn select(cards: &[String], manifests: &[String]) -> Option<String> {
    let mut wanted: Vec<&str> = Vec::new();
    for card in cards {
        let families = families(card);
        if !families.iter().any(|family| manifests.iter().any(|file| serves(file, family))) {
            return None;
        }
        for family in families {
            if !wanted.contains(family) {
                wanted.push(family);
            }
        }
    }
    let patterns: Vec<String> = wanted.iter().map(|family| format!("*{family}*")).collect();
    (!patterns.is_empty()).then(|| patterns.join(","))
}

/// Este arquivo é de um driver desta família, e de 64 bits?
fn serves(file: &str, family: &str) -> bool {
    file.contains(family) && !file.contains("i686") && !file.contains("i386")
}

/// O driver do núcleo de cada placa de vídeo, sem repetir.
fn cards(drm: &Path) -> Vec<String> {
    let mut cards: Vec<String> = entries(drm)
        .into_iter()
        .filter(|entry| name_of(entry).starts_with("renderD"))
        // Placa sem driver identificado entra vazia, e o vazio não é de família nenhuma.
        .map(|entry| entry.join("device/driver").canonicalize().map_or_else(|_| String::new(), |path| name_of(&path)))
        .collect();
    cards.sort();
    cards.dedup();
    cards
}

/// O nome dos arquivos de driver de Vulkan instalados, em minúsculas.
fn manifests() -> Vec<String> {
    let shared = std::env::var_os("XDG_DATA_DIRS").unwrap_or_default();
    let fixed = MANIFESTS.into_iter().map(PathBuf::from);
    fixed
        .chain(std::env::split_paths(&shared))
        .flat_map(|base| entries(&base.join("vulkan/icd.d")))
        .filter(|path| path.extension() == Some(OsStr::new("json")))
        .map(|path| name_of(&path).to_lowercase())
        .collect()
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Os arquivos desta máquina (Pop!_OS 24.04), que tem o Mesa de todas as placas e o driver da NVIDIA.
    const POP: [&str; 10] = [
        "asahi_icd.json",
        "freedreno_icd.json",
        "gfxstream_vk_icd.json",
        "intel_hasvk_icd.json",
        "intel_icd.json",
        "lvp_icd.json",
        "nouveau_icd.json",
        "nvidia_icd.json",
        "radeon_icd.json",
        "virtio_icd.json",
    ];

    fn texts(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| (*text).to_owned()).collect()
    }

    fn chosen(cards: &[&str], manifests: &[&str]) -> Option<String> {
        select(&texts(cards), &texts(manifests))
    }

    #[test]
    fn cada_placa_carrega_so_o_driver_dela() {
        assert_eq!(chosen(&["nvidia"], &POP).as_deref(), Some("*nvidia*"));
        assert_eq!(chosen(&["amdgpu"], &POP).as_deref(), Some("*radeon*,*amd*"));
        assert_eq!(chosen(&["i915"], &POP).as_deref(), Some("*intel*"));
        assert_eq!(chosen(&["xe"], &POP).as_deref(), Some("*intel*"));
        // O driver da própria AMD, no lugar do Mesa.
        assert_eq!(chosen(&["amdgpu"], &["amd_icd64.json"]).as_deref(), Some("*radeon*,*amd*"));
    }

    /// Notebook com duas placas: as duas seguem disponíveis, e quem escolhe entre elas é o sistema.
    #[test]
    fn com_duas_placas_ficam_os_dois_drivers() {
        assert_eq!(chosen(&["i915", "nvidia"], &POP).as_deref(), Some("*intel*,*nvidia*"));
        assert_eq!(chosen(&["i915", "nvidia", "xe"], &POP).as_deref(), Some("*intel*,*nvidia*"), "sem repetir");
    }

    /// Na dúvida não se escolhe nada: é melhor gastar memória do que ficar sem placa de vídeo.
    #[test]
    fn na_duvida_quem_escolhe_e_o_sistema() {
        assert_eq!(chosen(&[], &POP), None, "nenhuma placa");
        assert_eq!(chosen(&["virtio_gpu"], &POP), None, "máquina virtual");
        assert_eq!(chosen(&[""], &POP), None, "placa sem driver identificado");
        assert_eq!(chosen(&["radeon"], &POP), None, "placa antiga, talvez sem Vulkan");
        assert_eq!(chosen(&["nouveau"], &POP), None, "placa antiga, talvez sem Vulkan");
        assert_eq!(chosen(&["nvidia"], &[]), None, "driver de Vulkan não instalado");
        assert_eq!(chosen(&["nvidia"], &["radeon_icd.json", "lvp_icd.json"]), None);
        assert_eq!(chosen(&["amdgpu", "virtio_gpu"], &POP), None, "uma conhecida e outra não");
        assert_eq!(chosen(&["i915", "nvidia"], &["intel_icd.json"]), None, "uma com driver e outra sem");
        assert_eq!(chosen(&["amdgpu"], &["radeon_icd.i686.json"]), None, "só o de 32 bits");
    }

    fn planned(set: &[&str]) -> Vec<&'static str> {
        plan(&texts(&["nvidia"]), &texts(&POP), |name| set.contains(&name))
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn o_que_o_jogador_definiu_nao_e_trocado() {
        assert_eq!(planned(&[]), [BACKEND, DRIVERS, MALLOC]);
        for own in CHOSEN {
            assert_eq!(planned(&[own]), [MALLOC], "{own}");
        }
        assert_eq!(planned(&[MALLOC]), [BACKEND, DRIVERS]);
    }

    /// Sem Vulkan escolhido, o OpenGL continua valendo. Forçar um sem o outro deixaria o app sem placa.
    #[test]
    fn so_vulkan_apenas_com_o_driver_escolhido() {
        let names: Vec<_> =
            plan(&texts(&["virtio_gpu"]), &texts(&POP), |_| false).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, [MALLOC]);
    }

    /// O navegador não herda os ajustes do Guia, mas continua com os que são do jogador.
    #[test]
    fn so_se_tira_o_que_o_guia_definiu() {
        for set in [&[][..], &[MALLOC], &[BACKEND], &[BACKEND, MALLOC]] {
            let plan = planned(set);
            assert_eq!(defined(&plan.join(",")), plan, "{set:?}");
        }
        assert!(defined("").is_empty());
        assert!(defined("0").is_empty(), "o preparo foi desligado pelo jogador");
        assert!(defined("PATH,HOME").is_empty(), "só se tira o que é da lista");
    }

    /// Lê a pasta como o núcleo a monta: um link por placa, até a pasta do driver.
    #[test]
    fn le_o_driver_de_cada_placa() {
        let base = std::env::temp_dir().join(format!("gde-teste-drm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for (node, driver) in [("renderD128", "nvidia"), ("renderD129", "i915"), ("card1", "amdgpu")] {
            let real = base.join("drivers").join(driver);
            std::fs::create_dir_all(&real).unwrap();
            let device = base.join("drm").join(node).join("device");
            std::fs::create_dir_all(&device).unwrap();
            std::os::unix::fs::symlink(real, device.join("driver")).unwrap();
        }
        assert_eq!(cards(&base.join("drm")), ["i915", "nvidia"]);
        std::fs::create_dir_all(base.join("drm/renderD130/device")).unwrap();
        assert_eq!(cards(&base.join("drm")), ["", "i915", "nvidia"], "a sem driver não some");
        assert!(cards(&base.join("nada")).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
