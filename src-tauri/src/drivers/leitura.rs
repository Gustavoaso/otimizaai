//! Leitura dos drivers instalados pelo WMI (`Win32_PnPSignedDriver`), sem administrador.
//! Só existe no Windows; nos outros sistemas devolve erro e o command nem chega a chamar.

use super::regras::DriverBruto;

#[cfg(windows)]
pub fn ler() -> Result<Vec<DriverBruto>, String> {
    use serde::Deserialize;
    // PREMISSA: Win32_PnPSignedDriver expõe DeviceName, Manufacturer, DriverVersion, DriverDate (data CIM
    // que o crate `wmi` entrega como texto), IsSigned (bool) e DeviceClass; conferir numa VM com Windows 10 e 11.
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Linha {
        device_name: Option<String>,
        manufacturer: Option<String>,
        driver_version: Option<String>,
        driver_date: Option<String>,
        is_signed: Option<bool>,
        device_class: Option<String>,
    }
    let linhas: Vec<Linha> = wmi::WMIConnection::new()
        .and_then(|con| {
            con.raw_query("SELECT DeviceName, Manufacturer, DriverVersion, DriverDate, IsSigned, DeviceClass FROM Win32_PnPSignedDriver")
        })
        .map_err(|e| e.to_string())?;
    Ok(linhas
        .into_iter()
        .map(|l| DriverBruto {
            nome: l.device_name,
            fabricante: l.manufacturer,
            versao: l.driver_version,
            data: l.driver_date,
            assinado: l.is_signed,
            classe: l.device_class,
        })
        .collect())
}

#[cfg(not(windows))]
pub fn ler() -> Result<Vec<DriverBruto>, String> {
    Err("A leitura de drivers só existe no Windows.".to_string())
}
