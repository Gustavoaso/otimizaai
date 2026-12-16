//! As três coisas que tocam o sistema, atrás de interfaces para os testes usarem versões falsas:
//! ler os adaptadores, gravar o DNS (só o processo elevado) e o relógio (a contagem de 60 s).

use super::regras::{Adaptador, ConfigDns};

pub trait LeitorDns: Send + Sync {
    /// Adaptadores físicos conectados (Wi-Fi e Ethernet), com o DNS lido agora. Não exige administrador
    fn adaptadores(&self) -> Result<Vec<Adaptador>, String>;
}

pub trait AplicadorDns: Send + Sync {
    /// Grava o DNS do adaptador de índice `indice`. Só o processo elevado chama
    fn definir(&self, indice: u32, config: &ConfigDns) -> Result<(), String>;
}

pub trait Tempo: Send + Sync {
    fn agora_ms(&self) -> u64;
    fn dormir_ms(&self, ms: u64);
}

pub struct TempoReal;

impl Tempo for TempoReal {
    fn agora_ms(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
    }
    fn dormir_ms(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[cfg(test)]
pub mod teste {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    pub const GUID: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
    pub const OUTRO: &str = "11111111-2222-3333-4444-555555555555";

    pub fn adaptador(guid: &str, indice: u32, atual: ConfigDns) -> Adaptador {
        Adaptador { guid: guid.into(), indice, nome: "Wi-Fi".into(), descricao: "Intel Wi-Fi 6E AX211".into(), atual: Ok(atual) }
    }

    /// Pasta temporária própria de cada teste (os testes rodam em paralelo)
    pub fn pasta() -> PathBuf {
        let p = std::env::temp_dir().join(format!("otimizaai-teste-{}", crate::otimizacoes::avancado::servico::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// Adaptadores em memória: lê e grava no mesmo lugar, como o Windows faria
    pub struct DnsFalso {
        pub adaptadores: Mutex<Vec<Adaptador>>,
        pub leitura_falha: Mutex<Option<String>>,
        pub escrita_falha: Mutex<Option<String>>,
        /// Escritas feitas (índice e valor), na ordem
        pub escritas: Mutex<Vec<(u32, ConfigDns)>>,
    }

    impl DnsFalso {
        pub fn novo(adaptadores: Vec<Adaptador>) -> Self {
            DnsFalso { adaptadores: Mutex::new(adaptadores), leitura_falha: Mutex::new(None), escrita_falha: Mutex::new(None), escritas: Mutex::new(vec![]) }
        }

        pub fn config_de(&self, guid: &str) -> ConfigDns {
            self.adaptadores.lock().unwrap().iter().find(|a| a.guid == guid).unwrap().atual.clone().unwrap()
        }

        pub fn mudar(&self, guid: &str, c: ConfigDns) {
            self.adaptadores.lock().unwrap().iter_mut().find(|a| a.guid == guid).unwrap().atual = Ok(c);
        }
    }

    impl LeitorDns for DnsFalso {
        fn adaptadores(&self) -> Result<Vec<Adaptador>, String> {
            if let Some(e) = self.leitura_falha.lock().unwrap().clone() {
                return Err(e);
            }
            Ok(self.adaptadores.lock().unwrap().clone())
        }
    }

    impl AplicadorDns for DnsFalso {
        fn definir(&self, indice: u32, config: &ConfigDns) -> Result<(), String> {
            if let Some(e) = self.escrita_falha.lock().unwrap().clone() {
                return Err(e);
            }
            self.escritas.lock().unwrap().push((indice, config.clone()));
            let mut todos = self.adaptadores.lock().unwrap();
            let a = todos.iter_mut().find(|a| a.indice == indice).ok_or("sem adaptador com esse índice")?;
            a.atual = Ok(config.clone());
            Ok(())
        }
    }

    type Gancho = Box<dyn Fn(u64) + Send>;

    /// Relógio que só anda quando alguém dorme; o gancho recebe os ms decorridos a cada pausa
    pub struct TempoFalso {
        pub ms: Mutex<u64>,
        pub ao_dormir: Mutex<Option<Gancho>>,
    }

    impl TempoFalso {
        pub fn novo() -> Self {
            // Começa num horário realista (epoch) para os cálculos de `ate` fazerem sentido
            TempoFalso { ms: Mutex::new(1_800_000_000_000), ao_dormir: Mutex::new(None) }
        }
    }

    impl Tempo for TempoFalso {
        fn agora_ms(&self) -> u64 {
            *self.ms.lock().unwrap()
        }
        fn dormir_ms(&self, ms: u64) {
            let decorrido = {
                let mut t = self.ms.lock().unwrap();
                *t += ms;
                *t
            };
            if let Some(g) = self.ao_dormir.lock().unwrap().as_ref() {
                g(decorrido);
            }
        }
    }
}
