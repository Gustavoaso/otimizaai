//! GPU AMD no Windows pela ADLX (D-078, RN14f): nome, uso, temperatura e VRAM, sem administrador.
//! A ADLX é a biblioteca do driver Adrenalin (`amdadlx64.dll`). Não há crate nem SDK: a DLL é carregada
//! em tempo de execução (`LoadLibraryExW`/`GetProcAddress` declarados à mão) e as interfaces C++ por vtable
//! são escritas como `#[repr(C)]` a partir dos headers oficiais da AMD (github.com/GPUOpen-LibrariesAndSDKs/ADLX,
//! pasta `SDK/Include`), com o arquivo e as linhas citados em cada struct. Sem a DLL ou sem placa AMD a leitura
//! vira "sem leitura" com motivo `sem_amd`, nunca erro nem pânico.
//! Como na NVML (`nvml_leitor`), a leitura roda numa thread própria e o coletor de 1 s só lê o último
//! resultado guardado (RN11; a AMD diz que `GetCurrentGPUMetrics` "leva algum tempo": IPerformanceMonitoring.h:2354).
//! A interpretação dos valores é pura e testada em qualquer sistema; só o FFI fica em `cfg(windows)`.

pub use super::nvml_leitor::{DadosNvml as DadosAdlx, Leitura};
#[cfg_attr(not(windows), allow(unused_imports))]
use super::nvml_leitor::resolver;
use super::nvml_leitor::TEMPERATURA_MAXIMA_C;
#[cfg_attr(not(windows), allow(unused_imports))]
use super::wmi_leitor::validar;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

/// Sem a DLL, sem placa/driver AMD ou toda leitura falhando
pub const SEM_AMD: &str = "sem_amd";

#[cfg_attr(not(windows), allow(dead_code))]
static GUARDADA: Mutex<Option<(Instant, Leitura)>> = Mutex::new(None);

#[cfg_attr(not(windows), allow(dead_code))]
fn guardada() -> MutexGuard<'static, Option<(Instant, Leitura)>> {
    GUARDADA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Última leitura da ADLX. `None` = não se aplica (fora do Windows). No Windows sempre há resposta
pub fn ler() -> Option<Leitura> {
    #[cfg(windows)]
    {
        windows_impl::iniciar();
        Some(resolver(validar(&guardada(), Instant::now())))
    }
    #[cfg(not(windows))]
    None
}

/// Nome da placa AMD pelo registro, para quando a ADLX não o entrega (sem DLL, por exemplo). Lido uma vez
pub fn nome_alternativo() -> Option<String> {
    #[cfg(windows)]
    {
        static NOME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        NOME.get_or_init(|| escolher_nome_amd(&windows_impl::descricoes_de_video())).clone()
    }
    #[cfg(not(windows))]
    None
}

// ---- Interpretação (pura) ----

/// ADLXVersion.h:10-13 (2.0.0.125) e ADLXVersion.h:22-23: (major<<48)|(minor<<32)|(release<<16)|build
#[cfg_attr(not(windows), allow(dead_code))]
const VERSAO_COMPLETA: u64 = (2 << 48) | (0 << 32) | (0 << 16) | 125;

/// ADLXDefines.h:277-300 (enum ADLX_RESULT, na ordem do header), só para o texto do detalhe técnico
#[cfg_attr(not(windows), allow(dead_code))]
fn nome_resultado(codigo: i32) -> String {
    const NOMES: [&str; 19] = [
        "ADLX_OK",
        "ADLX_ALREADY_ENABLED",
        "ADLX_ALREADY_INITIALIZED",
        "ADLX_FAIL",
        "ADLX_INVALID_ARGS",
        "ADLX_BAD_VER",
        "ADLX_UNKNOWN_INTERFACE",
        "ADLX_TERMINATED",
        "ADLX_ADL_INIT_ERROR",
        "ADLX_NOT_FOUND",
        "ADLX_INVALID_OBJECT",
        "ADLX_ORPHAN_OBJECTS",
        "ADLX_NOT_SUPPORTED",
        "ADLX_PENDING_OPERATION",
        "ADLX_GPU_INACTIVE",
        "ADLX_GPU_IN_USE",
        "ADLX_TIMEOUT_OPERATION",
        "ADLX_NOT_ACTIVE",
        "ADLX_RESET_NEEDED",
    ];
    usize::try_from(codigo)
        .ok()
        .and_then(|i| NOMES.get(i))
        .map_or_else(|| format!("código {codigo}"), |n| (*n).to_string())
}

/// ADLX_SUCCEEDED (ADLXDefines.h:310): OK, ALREADY_ENABLED e ALREADY_INITIALIZED
#[cfg_attr(not(windows), allow(dead_code))]
fn iniciou(codigo: i32) -> bool {
    (0..=2).contains(&codigo)
}

/// ADLX_GPU_TYPE (ADLXDefines.h:422-424): 0 indefinido, 1 integrada, 2 discreta
#[cfg_attr(not(windows), allow(dead_code))]
const GPU_DISCRETA: i32 = 2;

/// PREMISSA: com várias placas AMD vale a primeira discreta; sem discreta, a de índice 0
#[cfg_attr(not(windows), allow(dead_code))]
fn escolher_indice(tipos: &[Option<i32>]) -> Option<usize> {
    if tipos.is_empty() {
        return None;
    }
    Some(tipos.iter().position(|t| *t == Some(GPU_DISCRETA)).unwrap_or(0))
}

#[cfg_attr(not(windows), allow(dead_code))]
fn temperatura_valida(graus: f64) -> Option<f32> {
    (graus.is_finite() && (0.0..=f64::from(TEMPERATURA_MAXIMA_C)).contains(&graus)).then_some(graus as f32)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn uso_valido(percentual: f64) -> Option<f32> {
    (percentual.is_finite() && percentual >= 0.0).then(|| percentual.min(100.0) as f32)
}

/// (usada, total) em MB. Total ausente ou zero: as duas ficam ausentes. Usada negativa, maior que o total ou
/// que falhou: só a usada fica ausente (o total, que vem de outra chamada, segue valendo)
#[cfg_attr(not(windows), allow(dead_code))]
fn vram_em_mb(usada_mb: &Result<i32, String>, total_mb: &Result<u32, String>) -> (Option<u64>, Option<u64>) {
    let Ok(total) = total_mb else { return (None, None) };
    if *total == 0 {
        return (None, None);
    }
    let usada = usada_mb.as_ref().ok().and_then(|u| u64::try_from(*u).ok()).filter(|u| *u <= u64::from(*total));
    (usada, Some(u64::from(*total)))
}

/// Resultados crus das chamadas da ADLX (erro já em texto) → leitura. Cada campo vale por si; só se todas
/// as chamadas falharem a placa conta como "sem AMD", com os erros juntos no detalhe
#[cfg_attr(not(windows), allow(dead_code))]
fn interpretar(
    nome: Result<String, String>,
    temperatura_graus: Result<f64, String>,
    uso_percentual: Result<f64, String>,
    vram_usada_mb: Result<i32, String>,
    vram_total_mb: Result<u32, String>,
) -> Leitura {
    let erros: Vec<&str> = [
        nome.as_ref().err(),
        temperatura_graus.as_ref().err(),
        uso_percentual.as_ref().err(),
        vram_usada_mb.as_ref().err(),
        vram_total_mb.as_ref().err(),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .collect();
    if erros.len() == 5 {
        return Leitura::Sem { motivo: SEM_AMD, detalhe: Some(erros.join("; ")) };
    }
    let (vram_usada_mb, vram_total_mb) = vram_em_mb(&vram_usada_mb, &vram_total_mb);
    Leitura::Dados(DadosAdlx {
        nome: nome.ok().filter(|n| !n.trim().is_empty()),
        temperatura_c: temperatura_graus.ok().and_then(temperatura_valida),
        uso_pct: uso_percentual.ok().and_then(uso_valido),
        vram_usada_mb,
        vram_total_mb,
    })
}

/// A primeira descrição de placa de vídeo do registro que seja AMD (o nome do modelo traz "AMD" ou "Radeon")
#[cfg_attr(not(windows), allow(dead_code))]
fn escolher_nome_amd(descricoes: &[String]) -> Option<String> {
    descricoes
        .iter()
        .map(|d| d.trim())
        .find(|d| {
            let minusculas = d.to_ascii_lowercase();
            minusculas.contains("radeon") || minusculas.contains("amd")
        })
        .map(String::from)
}

#[cfg(windows)]
mod windows_impl {
    use super::{
        guardada, iniciou, interpretar, nome_resultado, escolher_indice, Leitura, SEM_AMD, VERSAO_COMPLETA,
    };
    use crate::coleta::registro;
    use std::ffi::{c_char, c_long, c_uint, c_void, CStr};
    use std::marker::PhantomData;
    use std::ptr::{null, null_mut, NonNull};
    use std::sync::Once;
    use std::time::{Duration, Instant};

    /// PREMISSA: o mesmo intervalo do WMI e da NVML (2,5 s); validade de 10 s (RN14f)
    const INTERVALO: Duration = Duration::from_millis(2500);
    /// PREMISSA: ninguém tem mais que isto de placas AMD; limita um `Size` absurdo vindo da DLL
    const MAXIMO_DE_PLACAS: c_uint = 16;

    /// ADLX.h:25 (`ADLX_DLL_NAMEW`, 64 bits) e ADLX.h:46 (32 bits)
    #[cfg(target_pointer_width = "64")]
    const NOME_DLL: &str = "amdadlx64.dll";
    #[cfg(not(target_pointer_width = "64"))]
    const NOME_DLL: &str = "amdadlx32.dll";

    /// Da documentação da Microsoft (não do header da AMD): `LOAD_LIBRARY_SEARCH_DEFAULT_DIRS` procura na pasta
    /// do app, na System32 e nas pastas adicionadas, e não na pasta atual nem no PATH (evita DLL plantada)
    const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x0000_1000;

    #[allow(non_snake_case)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(nome: *const u16, arquivo: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(modulo: *mut c_void, nome: *const c_char) -> *mut c_void;
        fn FreeLibrary(modulo: *mut c_void) -> i32;
    }

    // ---- Interfaces da ADLX (vtables na ordem dos headers; slot que não usamos é só um ponteiro) ----
    // ADLX_STD_CALL = __stdcall (ADLXDefines.h:100) = "system"; ADLX_CDECL_CALL = __cdecl (ADLXDefines.h:101) = "C"

    type Resultado = i32; // ADLX_RESULT é um enum C (int)
    type Slot = *const c_void;
    type Este = *mut c_void;

    /// IADLXInterface (ADLXDefines.h:1274-1280): Acquire, Release, QueryInterface
    #[repr(C)]
    struct Base {
        acquire: Slot,
        release: unsafe extern "system" fn(Este) -> c_long,
        query_interface: Slot,
    }

    /// IADLXSystemVtbl (ISystem.h:1195-1210). Não herda IADLXInterface: não há Release (o ADLXTerminate cuida)
    #[repr(C)]
    struct VtblSistema {
        hybrid_graphics_type: Slot,
        get_gpus: unsafe extern "system" fn(Este, *mut *mut c_void) -> Resultado,
        query_interface: Slot,
        get_displays_services: Slot,
        get_desktops_services: Slot,
        get_gpus_changed_handling: Slot,
        enable_log: Slot,
        get_3d_settings_services: Slot,
        get_gpu_tuning_services: Slot,
        get_performance_monitoring_services: unsafe extern "system" fn(Este, *mut *mut c_void) -> Resultado,
    }

    /// IADLXGPUListVtbl (ISystem.h:606-627): Size, Empty, Begin, End, At, Clear, Remove_Back, Add_Back, At_GPUList
    #[repr(C)]
    struct VtblLista {
        base: Base,
        size: unsafe extern "system" fn(Este) -> c_uint,
        empty_begin_end_at_clear_remove_add: [Slot; 7],
        at_gpu_list: unsafe extern "system" fn(Este, c_uint, *mut *mut c_void) -> Resultado,
    }

    /// IADLXGPUVtbl (ISystem.h:486-510): VendorId, ASICFamilyType, Type, IsExternal, Name, DriverPath,
    /// PNPString, HasDesktops, TotalVRAM
    #[repr(C)]
    struct VtblGpu {
        base: Base,
        vendor_id: Slot,
        asic_family_type: Slot,
        tipo: unsafe extern "system" fn(Este, *mut i32) -> Resultado,
        is_external: Slot,
        nome: unsafe extern "system" fn(Este, *mut *const c_char) -> Resultado,
        driver_path: Slot,
        pnp_string: Slot,
        has_desktops: Slot,
        total_vram: unsafe extern "system" fn(Este, *mut c_uint) -> Resultado,
    }

    /// IADLXPerformanceMonitoringServicesVtbl (IPerformanceMonitoring.h:2490-2518): 15 métodos (de
    /// GetSamplingIntervalRange até GetCurrentAllMetrics) e então GetCurrentGPUMetrics
    #[repr(C)]
    struct VtblServicos {
        base: Base,
        de_sampling_interval_range_ate_current_all_metrics: [Slot; 15],
        get_current_gpu_metrics: unsafe extern "system" fn(Este, Este, *mut *mut c_void) -> Resultado,
    }

    /// IADLXGPUMetricsVtbl (IPerformanceMonitoring.h:1084-1104). GPUVRAM = "GPU VRAM usage metric" em MB
    /// (IsSupportedGPUVRAM, IPerformanceMonitoring.h:202-210; GPUVRAM, IPerformanceMonitoring.h:1005-1025)
    #[repr(C)]
    struct VtblMetricas {
        base: Base,
        time_stamp: Slot,
        gpu_usage: unsafe extern "system" fn(Este, *mut f64) -> Resultado,
        gpu_clock_speed: Slot,
        gpu_vram_clock_speed: Slot,
        gpu_temperature: unsafe extern "system" fn(Este, *mut f64) -> Resultado,
        hotspot_power_total_board_power_fan_speed: [Slot; 4],
        gpu_vram: unsafe extern "system" fn(Este, *mut i32) -> Resultado,
    }

    trait Vtbl {
        fn base(&self) -> &Base;
    }
    macro_rules! com_vtbl {
        ($($tipo:ty),*) => { $(impl Vtbl for $tipo { fn base(&self) -> &Base { &self.base } })* };
    }
    com_vtbl!(VtblLista, VtblGpu, VtblServicos, VtblMetricas);

    /// Posição de cada método usado, contada direto nos headers (0 = primeiro ponteiro da vtable): se a struct
    /// acima sair do lugar, a compilação para Windows falha em vez de chamar o método errado
    const _: () = {
        use std::mem::{offset_of, size_of};
        const P: usize = size_of::<usize>();
        assert!(offset_of!(VtblSistema, get_gpus) == P); // ISystem.h:1198-1199
        assert!(offset_of!(VtblSistema, get_performance_monitoring_services) == 9 * P); // ISystem.h:1207
        assert!(offset_of!(VtblLista, size) == 3 * P); // ISystem.h:609-614
        assert!(offset_of!(VtblLista, at_gpu_list) == 11 * P); // ISystem.h:624
        assert!(offset_of!(VtblGpu, tipo) == 5 * P); // ISystem.h:496
        assert!(offset_of!(VtblGpu, nome) == 7 * P); // ISystem.h:498
        assert!(offset_of!(VtblGpu, total_vram) == 11 * P); // ISystem.h:502
        assert!(offset_of!(VtblServicos, get_current_gpu_metrics) == 18 * P); // IPerformanceMonitoring.h:2513
        assert!(offset_of!(VtblMetricas, gpu_usage) == 4 * P); // IPerformanceMonitoring.h:1093
        assert!(offset_of!(VtblMetricas, gpu_temperature) == 7 * P); // IPerformanceMonitoring.h:1096
        assert!(offset_of!(VtblMetricas, gpu_vram) == 12 * P); // IPerformanceMonitoring.h:1101
    };

    #[repr(C)]
    struct Objeto<V> {
        vtbl: *const V,
    }

    /// Uma interface com contagem de referência: o `Drop` chama `Release` (os headers mandam descartar toda
    /// interface devolvida: ISystem.h:853 GetGPUs, IPerformanceMonitoring.h:2354). Sem isso o `ADLXTerminate`
    /// devolve ADLX_ORPHAN_OBJECTS (ADLXDefines.h:291, "qualquer interface aponta para memória inválida")
    struct Ref<V: Vtbl> {
        ptr: NonNull<Objeto<V>>,
        _vtbl: PhantomData<V>,
    }

    impl<V: Vtbl> Ref<V> {
        /// `bruto` é o ponteiro que a ADLX devolveu (nulo = não devolveu)
        fn nova(bruto: *mut c_void) -> Option<Self> {
            NonNull::new(bruto.cast::<Objeto<V>>()).map(|ptr| Ref { ptr, _vtbl: PhantomData })
        }
        fn este(&self) -> Este {
            self.ptr.as_ptr().cast()
        }
        fn vtbl(&self) -> &V {
            // SAFETY: a ADLX devolveu um objeto vivo (mantido pela nossa referência) cujo primeiro campo é o vtbl
            unsafe { &*(*self.ptr.as_ptr()).vtbl }
        }
    }

    impl<V: Vtbl> Drop for Ref<V> {
        fn drop(&mut self) {
            // SAFETY: devolve a referência que a ADLX nos deu; o objeto não é mais usado depois
            unsafe { (self.vtbl().base().release)(self.este()) };
        }
    }

    fn ok(codigo: Resultado, contexto: &str) -> Result<(), String> {
        if codigo == 0 { Ok(()) } else { Err(format!("{contexto}: {}", nome_resultado(codigo))) }
    }

    fn valor<T: Default>(contexto: &str, chamada: impl FnOnce(*mut T) -> Resultado) -> Result<T, String> {
        let mut v = T::default();
        ok(chamada(&mut v), contexto)?;
        Ok(v)
    }

    fn texto_c(contexto: &str, chamada: impl FnOnce(*mut *const c_char) -> Resultado) -> Result<String, String> {
        let mut p: *const c_char = null();
        ok(chamada(&mut p), contexto)?;
        if p.is_null() {
            return Err(format!("{contexto}: texto nulo"));
        }
        // SAFETY: a ADLX devolve texto terminado em zero que pertence ao objeto; copiamos na hora
        Ok(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    /// A DLL carregada; `FreeLibrary` só depois do `ADLXTerminate` (ordem dos campos de `Sessao`)
    struct Dll(*mut c_void);

    impl Dll {
        fn carregar() -> Result<Dll, String> {
            let nome: Vec<u16> = NOME_DLL.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `nome` é UTF-16 terminado em zero e vive durante a chamada
            let modulo = unsafe { LoadLibraryExW(nome.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
            if modulo.is_null() {
                return Err(format!("{NOME_DLL} não carregou: {}", std::io::Error::last_os_error()));
            }
            Ok(Dll(modulo))
        }

        /// Endereço de uma função exportada (nome terminado em zero)
        fn funcao(&self, nome: &'static [u8]) -> Option<*mut c_void> {
            debug_assert!(nome.ends_with(&[0]));
            // SAFETY: `self.0` é um módulo carregado e `nome` termina em zero
            let p = unsafe { GetProcAddress(self.0, nome.as_ptr().cast()) };
            (!p.is_null()).then_some(p)
        }
    }

    impl Drop for Dll {
        fn drop(&mut self) {
            // SAFETY: módulo que carregamos; nada da ADLX é usado depois (o Terminate já rodou)
            unsafe { FreeLibrary(self.0) };
        }
    }

    type Inicia = unsafe extern "C" fn(u64, *mut *mut c_void) -> Resultado;
    type Inicia2 = unsafe extern "C" fn(u64, *mut *mut c_void, *mut *mut c_void) -> Resultado;
    type Termina = unsafe extern "C" fn() -> Resultado;

    /// Uma sessão da ADLX aberta: sistema, serviços de desempenho e o `ADLXTerminate` para encerrar
    struct Sessao {
        sistema: Este,
        servicos: Option<Ref<VtblServicos>>,
        terminar: Termina,
        _dll: Dll, // por último: o FreeLibrary vem depois do Terminate
    }

    impl Drop for Sessao {
        fn drop(&mut self) {
            // Release de tudo antes do ADLXTerminate (ADLX_ORPHAN_OBJECTS se sobrar objeto)
            self.servicos = None;
            // SAFETY: função exportada pela DLL ainda carregada (o campo `_dll` é descartado depois)
            let codigo = unsafe { (self.terminar)() };
            if codigo != 0 {
                registro::registrar("adlx_terminate", &format!("ADLXTerminate: {}", nome_resultado(codigo)));
            }
        }
    }

    /// Tenta `ADLXInitialize2`/`ADLXInitialize` (ADLX.h:301 e 339 (C: 420-421)) e, se o driver recusar a versão do header
    /// (ADLX_BAD_VER, ADLXDefines.h:285), as variantes `...WithIncompatibleDriver` (ADLX.h:136-166), como o
    /// ADLXHelper da AMD (ADLXHelper.c:160-185). Nas variantes "2" o segundo ponteiro devolve o IADLMapping,
    /// que não usamos e que também não tem Release
    fn inicializar(dll: &Dll) -> Result<Este, String> {
        let candidatas: [(&'static [u8], &'static [u8], &str); 2] = [
            (b"ADLXInitialize2\0", b"ADLXInitialize\0", "ADLXInitialize"),
            (b"ADLXInitializeWithIncompatibleDriver2\0", b"ADLXInitializeWithIncompatibleDriver\0", "ADLXInitializeWithIncompatibleDriver"),
        ];
        let mut erros = Vec::new();
        for (nome2, nome1, rotulo) in candidatas {
            let mut sistema: *mut c_void = null_mut();
            let codigo = if let Some(p) = dll.funcao(nome2) {
                let mut mapeamento: *mut c_void = null_mut();
                // SAFETY: assinatura de ADLXInitialize2_Fn em ADLX.h:339/421 (cdecl; endereço exportado com esse nome)
                let f: Inicia2 = unsafe { std::mem::transmute::<*mut c_void, Inicia2>(p) };
                unsafe { f(VERSAO_COMPLETA, &mut sistema, &mut mapeamento) }
            } else if let Some(p) = dll.funcao(nome1) {
                // SAFETY: assinatura de ADLXInitialize_Fn em ADLX.h:301/420
                let f: Inicia = unsafe { std::mem::transmute::<*mut c_void, Inicia>(p) };
                unsafe { f(VERSAO_COMPLETA, &mut sistema) }
            } else {
                erros.push(format!("{rotulo}: função não exportada"));
                continue;
            };
            if iniciou(codigo) && !sistema.is_null() {
                return Ok(sistema);
            }
            erros.push(format!("{rotulo}: {}", nome_resultado(codigo)));
        }
        Err(erros.join("; "))
    }

    impl Sessao {
        fn abrir() -> Result<Sessao, String> {
            let dll = Dll::carregar()?;
            let terminar = dll.funcao(b"ADLXTerminate\0").ok_or("ADLXTerminate não exportada pela DLL")?;
            // SAFETY: assinatura de ADLXTerminate_Fn em ADLX.h:415/423 (cdecl, sem argumentos)
            let terminar: Termina = unsafe { std::mem::transmute::<*mut c_void, Termina>(terminar) };
            let sistema = inicializar(&dll)?;
            // Daqui em diante o `Drop` de `Sessao` chama o Terminate
            let mut sessao = Sessao { sistema, servicos: None, terminar, _dll: dll };
            let mut bruto: *mut c_void = null_mut();
            // SAFETY: `sistema` é o IADLXSystem que a ADLX acabou de devolver (vivo até o Terminate)
            let codigo = unsafe { (sessao.vtbl_sistema().get_performance_monitoring_services)(sistema, &mut bruto) };
            ok(codigo, "GetPerformanceMonitoringServices")?;
            sessao.servicos = Some(Ref::nova(bruto).ok_or("GetPerformanceMonitoringServices: serviço nulo")?);
            Ok(sessao)
        }

        fn vtbl_sistema(&self) -> &VtblSistema {
            // SAFETY: IADLXSystem vivo; o primeiro campo do objeto é o ponteiro da vtable (ISystem.h:1212-1215)
            unsafe { &*(*self.sistema.cast::<Objeto<VtblSistema>>()).vtbl }
        }

        fn ler(&self) -> Leitura {
            self.consultar().unwrap_or_else(|erro| Leitura::Sem { motivo: SEM_AMD, detalhe: Some(erro) })
        }

        /// PREMISSA: ver `escolher_indice` (discreta primeiro)
        fn consultar(&self) -> Result<Leitura, String> {
            let servicos = self.servicos.as_ref().ok_or("sessão sem serviços de desempenho")?;
            let mut bruto: *mut c_void = null_mut();
            // SAFETY: sistema vivo (ver `vtbl_sistema`); `bruto` recebe a lista, que descartamos pelo `Ref`
            ok(unsafe { (self.vtbl_sistema().get_gpus)(self.sistema, &mut bruto) }, "GetGPUs")?;
            let lista: Ref<VtblLista> = Ref::nova(bruto).ok_or("GetGPUs: lista nula")?;
            // SAFETY: lista viva
            let quantidade = unsafe { (lista.vtbl().size)(lista.este()) }.min(MAXIMO_DE_PLACAS);
            let mut placas: Vec<Ref<VtblGpu>> = Vec::new();
            for i in 0..quantidade {
                let mut placa: *mut c_void = null_mut();
                // SAFETY: lista viva e `i` menor que o tamanho
                let codigo = unsafe { (lista.vtbl().at_gpu_list)(lista.este(), i, &mut placa) };
                if let (true, Some(p)) = (codigo == 0, Ref::nova(placa)) {
                    placas.push(p);
                }
            }
            let tipos: Vec<Option<i32>> = placas
                // SAFETY: placa viva
                .iter()
                .map(|p| valor("Type", |t| unsafe { (p.vtbl().tipo)(p.este(), t) }).ok())
                .collect();
            let indice = escolher_indice(&tipos).ok_or("a ADLX não listou nenhuma GPU AMD")?;
            let placa = &placas[indice];

            // SAFETY (todas as chamadas abaixo): placa, serviços e métricas vivos até o fim desta função
            let nome = texto_c("Name", |t| unsafe { (placa.vtbl().nome)(placa.este(), t) });
            let total = valor("TotalVRAM", |t| unsafe { (placa.vtbl().total_vram)(placa.este(), t) });
            let metricas = valor::<*mut c_void>("GetCurrentGPUMetrics", |m| unsafe {
                (servicos.vtbl().get_current_gpu_metrics)(servicos.este(), placa.este(), m)
            })
            .and_then(|m| Ref::<VtblMetricas>::nova(m).ok_or_else(|| "GetCurrentGPUMetrics: métricas nulas".to_string()));
            let (uso, temperatura, vram_usada) = match &metricas {
                Ok(m) => (
                    valor("GPUUsage", |v| unsafe { (m.vtbl().gpu_usage)(m.este(), v) }),
                    valor("GPUTemperature", |v| unsafe { (m.vtbl().gpu_temperature)(m.este(), v) }),
                    valor("GPUVRAM", |v| unsafe { (m.vtbl().gpu_vram)(m.este(), v) }),
                ),
                Err(e) => (Err(e.clone()), Err(e.clone()), Err(e.clone())),
            };
            Ok(interpretar(nome, temperatura, uso, vram_usada, total))
        }
    }

    /// Sobe a thread uma única vez
    pub fn iniciar() {
        static UMA_VEZ: Once = Once::new();
        UMA_VEZ.call_once(|| {
            if let Err(e) = std::thread::Builder::new().name("leitor-adlx".into()).spawn(laco) {
                let texto = format!("thread do leitor ADLX não iniciou: {e}");
                registro::registrar("adlx", &texto);
                *guardada() = Some((Instant::now(), Leitura::Sem { motivo: SEM_AMD, detalhe: Some(texto) }));
            }
        });
    }

    fn laco() {
        let mut sessao: Option<Sessao> = None;
        loop {
            // Pânico numa volta não mata a thread: a sessão é encerrada (Drop) e a próxima volta recomeça
            let volta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| volta(&mut sessao)));
            if volta.is_err() {
                sessao = None;
                registro::registrar("adlx_thread", "pânico numa volta da leitura ADLX; a thread continua");
            }
            std::thread::sleep(INTERVALO);
        }
    }

    fn volta(sessao: &mut Option<Sessao>) {
        let leitura = ler_adlx(sessao);
        match &leitura {
            Leitura::Sem { detalhe: Some(texto), .. } => registro::registrar("adlx", texto),
            _ => registro::limpar("adlx"),
        }
        *guardada() = Some((Instant::now(), leitura));
    }

    /// Abre a sessão se preciso (sem DLL ou sem placa/driver AMD o `abrir` falha) e lê a placa.
    /// Leitura toda ruim encerra a sessão para a próxima volta abrir de novo
    fn ler_adlx(sessao: &mut Option<Sessao>) -> Leitura {
        if sessao.is_none() {
            match Sessao::abrir() {
                Ok(aberta) => *sessao = Some(aberta),
                Err(e) => return Leitura::Sem { motivo: SEM_AMD, detalhe: Some(format!("ADLX: {e}")) },
            }
        }
        let leitura = sessao.as_ref().map_or_else(
            || Leitura::Sem { motivo: SEM_AMD, detalhe: Some("sessão ADLX ausente".to_string()) },
            Sessao::ler,
        );
        if matches!(leitura, Leitura::Sem { .. }) {
            *sessao = None;
        }
        leitura
    }

    /// `DriverDesc` de cada placa de vídeo do registro (HKLM, só leitura); mesma chave da VRAM da RN14c
    pub fn descricoes_de_video() -> Vec<String> {
        use windows_registry::LOCAL_MACHINE;
        const CLASSE_VIDEO: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11cd-bfc1-08002be10318}";
        let Ok(classe) = LOCAL_MACHINE.open(CLASSE_VIDEO) else { return Vec::new() };
        let Ok(subchaves) = classe.keys() else { return Vec::new() };
        subchaves
            .filter_map(|nome| classe.open(&nome).ok()?.get_string("DriverDesc").ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn erro(texto: &str) -> String {
        texto.to_string()
    }

    #[test]
    fn mapeia_todos_os_campos_da_placa() {
        let l = interpretar(Ok("AMD Radeon RX 6700 XT".into()), Ok(58.5), Ok(37.0), Ok(2048), Ok(12288));
        assert_eq!(
            l,
            Leitura::Dados(DadosAdlx {
                nome: Some("AMD Radeon RX 6700 XT".into()),
                temperatura_c: Some(58.5),
                uso_pct: Some(37.0),
                vram_usada_mb: Some(2048),
                vram_total_mb: Some(12288),
            })
        );
    }

    #[test]
    fn gpu_parada_e_zero_e_nao_ausente() {
        let Leitura::Dados(d) = interpretar(Ok("X".into()), Ok(33.0), Ok(0.0), Ok(0), Ok(8192)) else {
            panic!("esperava dados");
        };
        assert_eq!((d.uso_pct, d.vram_usada_mb), (Some(0.0), Some(0)));
    }

    #[test]
    fn campo_que_falha_fica_ausente_e_os_outros_continuam() {
        let Leitura::Dados(d) = interpretar(Ok("X".into()), Err(erro("sem sensor")), Ok(10.0), Err(erro("sem vram")), Ok(4096)) else {
            panic!("esperava dados");
        };
        assert_eq!((d.temperatura_c, d.vram_usada_mb), (None, None));
        // o total vem de outra chamada e segue valendo
        assert_eq!((d.vram_total_mb, d.uso_pct, d.nome.as_deref()), (Some(4096), Some(10.0), Some("X")));
    }

    #[test]
    fn valores_fora_do_possivel_nao_viram_leitura() {
        assert_eq!(temperatura_valida(150.0), Some(150.0));
        for ruim in [150.1, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(temperatura_valida(ruim), None, "{ruim}");
        }
        assert_eq!(uso_valido(250.0), Some(100.0));
        assert_eq!(uso_valido(-0.5), None);
        assert_eq!(uso_valido(f64::NAN), None);
    }

    #[test]
    fn vram_so_vale_dentro_do_total() {
        assert_eq!(vram_em_mb(&Ok(100), &Ok(0)), (None, None));
        assert_eq!(vram_em_mb(&Ok(100), &Err(erro("x"))), (None, None));
        assert_eq!(vram_em_mb(&Ok(8192), &Ok(8192)), (Some(8192), Some(8192)));
        // usada maior que o total ou negativa: sem a usada, o total fica
        assert_eq!(vram_em_mb(&Ok(9000), &Ok(8192)), (None, Some(8192)));
        assert_eq!(vram_em_mb(&Ok(-1), &Ok(8192)), (None, Some(8192)));
    }

    #[test]
    fn nome_vazio_nao_conta_como_nome() {
        let Leitura::Dados(d) = interpretar(Ok("  ".into()), Ok(50.0), Ok(1.0), Ok(1), Ok(2)) else { panic!("esperava dados") };
        assert_eq!(d.nome, None);
    }

    #[test]
    fn todas_as_chamadas_falhando_e_sem_amd_com_o_detalhe() {
        let l = interpretar(Err(erro("a")), Err(erro("b")), Err(erro("c")), Err(erro("d")), Err(erro("e")));
        assert_eq!(l, Leitura::Sem { motivo: SEM_AMD, detalhe: Some("a; b; c; d; e".into()) });
    }

    #[test]
    fn escolhe_a_discreta_e_senao_a_primeira() {
        assert_eq!(escolher_indice(&[]), None);
        assert_eq!(escolher_indice(&[Some(1), Some(2)]), Some(1));
        assert_eq!(escolher_indice(&[Some(1)]), Some(0));
        assert_eq!(escolher_indice(&[None, Some(1)]), Some(0));
        assert_eq!(escolher_indice(&[Some(2), Some(2)]), Some(0));
    }

    #[test]
    fn versao_completa_segue_a_formula_do_header() {
        // ADLXVersion.h: major 2, minor 0, release 0, build 125
        assert_eq!(VERSAO_COMPLETA, 0x0002_0000_0000_007D);
    }

    #[test]
    fn codigos_de_resultado_seguem_a_ordem_do_enum() {
        assert_eq!(nome_resultado(0), "ADLX_OK");
        assert_eq!(nome_resultado(5), "ADLX_BAD_VER");
        assert_eq!(nome_resultado(11), "ADLX_ORPHAN_OBJECTS");
        assert_eq!(nome_resultado(18), "ADLX_RESET_NEEDED");
        assert_eq!(nome_resultado(19), "código 19");
        assert_eq!(nome_resultado(-1), "código -1");
    }

    #[test]
    fn so_ok_e_os_dois_ja_habilitados_contam_como_sucesso() {
        assert!([0, 1, 2].iter().all(|c| iniciou(*c)));
        assert!(![3, 5, -1].iter().any(|c| iniciou(*c)));
    }

    #[test]
    fn nome_pelo_registro_so_aceita_placa_amd() {
        let lista = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(escolher_nome_amd(&lista(&["Microsoft Basic Display", " AMD Radeon(TM) Graphics ", "NVIDIA X"])).as_deref(), Some("AMD Radeon(TM) Graphics"));
        assert_eq!(escolher_nome_amd(&lista(&["RADEON RX 580"])).as_deref(), Some("RADEON RX 580"));
        assert_eq!(escolher_nome_amd(&lista(&["NVIDIA GeForce RTX 3060", "Intel(R) UHD Graphics"])), None);
        assert_eq!(escolher_nome_amd(&[]), None);
    }

    #[test]
    fn fora_do_windows_nao_se_aplica() {
        if cfg!(not(windows)) {
            assert_eq!(ler(), None);
            assert_eq!(nome_alternativo(), None);
        }
    }
}
