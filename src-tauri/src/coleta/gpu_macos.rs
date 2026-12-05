//! Uso e nome da GPU pelo registro do IOKit (o mesmo que `ioreg -c IOAccelerator`
//! mostra, sem sudo). Leitura direta para não abrir um processo por segundo (RN11).

use core_foundation::base::{CFType, CFTypeRef, TCFType, kCFAllocatorDefault};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef, CFMutableDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use std::ffi::{CStr, c_char};

type IoObject = u32;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(nome: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(
        porta: u32,
        filtro: CFDictionaryRef,
        iterador: *mut IoObject,
    ) -> i32;
    fn IOIteratorNext(iterador: IoObject) -> IoObject;
    fn IORegistryEntryCreateCFProperty(
        entrada: IoObject,
        chave: CFStringRef,
        alocador: core_foundation::base::CFAllocatorRef,
        opcoes: u32,
    ) -> CFTypeRef;
    fn IOObjectRelease(objeto: IoObject) -> i32;
}

const CLASSE_ACELERADOR: &CStr = c"IOAccelerator";
/// Zero é o `kIOMainPortDefault`
const PORTA_PADRAO: u32 = 0;

/// Dono de um objeto do IOKit: libera ao sair de escopo
struct ObjetoIo(IoObject);

impl Drop for ObjetoIo {
    fn drop(&mut self) {
        // SAFETY: o objeto não é zero, é nosso e só é liberado aqui
        unsafe { IOObjectRelease(self.0) };
    }
}

impl ObjetoIo {
    fn novo(objeto: IoObject) -> Option<Self> {
        (objeto != 0).then(|| Self(objeto))
    }

    fn propriedade(&self, chave: &'static str) -> Option<CFType> {
        let chave = CFString::from_static_string(chave);
        // SAFETY: entrada e chave válidas durante a chamada
        let valor = unsafe {
            IORegistryEntryCreateCFProperty(
                self.0,
                chave.as_concrete_TypeRef(),
                kCFAllocatorDefault,
                0,
            )
        };
        // SAFETY: "Create" entrega uma referência nossa; o CFType a libera no drop
        (!valor.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(valor) })
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct LeituraGpu {
    pub uso_pct: Option<f32>,
    pub nome: Option<String>,
}

/// Lê o primeiro acelerador que informa uso; sem nenhum, tudo fica `None`
pub fn ler() -> LeituraGpu {
    let mut iterador: IoObject = 0;
    // SAFETY: o filtro criado é consumido (liberado) por GetMatchingServices
    let resultado = unsafe {
        let filtro = IOServiceMatching(CLASSE_ACELERADOR.as_ptr());
        if filtro.is_null() {
            return LeituraGpu::default();
        }
        IOServiceGetMatchingServices(PORTA_PADRAO, filtro, &mut iterador)
    };
    let Some(iterador) = ObjetoIo::novo(iterador).filter(|_| resultado == 0) else {
        return LeituraGpu::default();
    };

    // SAFETY: iterador válido enquanto `iterador` viver
    std::iter::from_fn(|| ObjetoIo::novo(unsafe { IOIteratorNext(iterador.0) }))
        .find_map(|acelerador| {
            let uso = extrair_uso(&acelerador.propriedade("PerformanceStatistics")?)?;
            Some(LeituraGpu {
                uso_pct: Some(uso),
                nome: acelerador.propriedade("model").and_then(|m| extrair_nome(&m)),
            })
        })
        .unwrap_or_default()
}

/// `PerformanceStatistics."Device Utilization %"`, só se for número de 0 a 100
fn extrair_uso(estatisticas: &CFType) -> Option<f32> {
    if !estatisticas.instance_of::<CFDictionary>() {
        return None;
    }
    // SAFETY: tipo conferido acima; dicionários do registro têm chaves CFString
    let dicionario: CFDictionary<CFString, CFType> = unsafe {
        CFDictionary::wrap_under_get_rule(estatisticas.as_CFTypeRef() as CFDictionaryRef)
    };
    let uso = dicionario
        .find(CFString::from_static_string("Device Utilization %"))?
        .downcast::<CFNumber>()?
        .to_i64()?;
    // Fora da faixa é leitura ruim: descarta em vez de ajustar para o limite
    (0..=100).contains(&uso).then_some(uso as f32)
}

fn extrair_nome(modelo: &CFType) -> Option<String> {
    let nome = modelo.downcast::<CFString>()?.to_string();
    (!nome.is_empty()).then_some(nome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estatisticas(chave: &'static str, valor: CFType) -> CFType {
        CFDictionary::from_CFType_pairs(&[(CFString::from_static_string(chave), valor)])
            .as_CFType()
    }

    fn uso_de(valor: i64) -> Option<f32> {
        extrair_uso(&estatisticas(
            "Device Utilization %",
            CFNumber::from(valor).as_CFType(),
        ))
    }

    #[test]
    fn extrai_uso_dentro_da_faixa() {
        assert_eq!(uso_de(0), Some(0.0));
        assert_eq!(uso_de(23), Some(23.0));
        assert_eq!(uso_de(100), Some(100.0));
    }

    #[test]
    fn recusa_uso_fora_da_faixa() {
        assert_eq!(uso_de(-1), None);
        assert_eq!(uso_de(101), None);
        assert_eq!(uso_de(i64::MAX), None);
    }

    #[test]
    fn recusa_ausencia_e_tipo_errado() {
        let texto = CFString::from_static_string("23").as_CFType();
        let numero = CFNumber::from(23_i64).as_CFType();

        assert_eq!(extrair_uso(&estatisticas("Device Utilization %", texto)), None);
        assert_eq!(extrair_uso(&estatisticas("Renderer Utilization %", numero.clone())), None);
        assert_eq!(extrair_uso(&numero), None);
    }

    #[test]
    fn nome_so_de_texto_preenchido() {
        let texto = |t: &'static str| CFString::from_static_string(t).as_CFType();

        assert_eq!(extrair_nome(&texto("Apple M2")), Some("Apple M2".to_string()));
        assert_eq!(extrair_nome(&texto("")), None);
        assert_eq!(extrair_nome(&CFNumber::from(2_i64).as_CFType()), None);
    }
}
