// sensores-helper (D-090, D-092, RN30): só lê. Iniciado pela tarefa agendada "OtimizaAi-Sensores" (criada pelo instalador,
// privilégio alto, SEM argumentos): qualquer argumento é recusado, então nenhum processo comum consegue usá-lo para
// escrever em lugar escolhido por ele.
// Troca com o app: pasta fixa %ProgramData%\OtimizaAi\sensores\, criada aqui (elevado) com escrita só para
// Administradores/SYSTEM e leitura para Users. Recusa a pasta que for link, de outro dono ou com escrita para outros.
// Grava sensores.json por rename atômico a cada segundo e encerra quando nenhum processo do app (otimizaai.exe da mesma
// pasta de instalação) existe há cerca de 3 s; apaga a saída ao sair. Formato: {"cpu_temp":55.0,"gpu_temp":48.0}
// (campo ausente = sensor não entregou; nunca 0 inventado).
// Códigos de saída: 0 normal, 2 a biblioteca/driver não abriu, 64 argumentos, 65 pasta de troca insegura.
using System.Diagnostics;
using System.Globalization;
using System.Security.AccessControl;
using System.Security.Principal;
using LibreHardwareMonitor.Hardware;

if (args.Length != 0)
{
    Console.Error.WriteLine("uso: sensores-helper (sem argumentos)");
    return 64;
}

static SecurityIdentifier Sid(WellKnownSidType tipo) => new(tipo, null);

// Processo elevado nunca segue link: pasta e arquivos (saída, .tmp) não podem ser ponto de reanálise
// (junction/symlink). Erro na checagem = recusa.
static bool ComLink(string caminho)
{
    try
    {
        if (!File.Exists(caminho) && !Directory.Exists(caminho)) return false;
        return (File.GetAttributes(caminho) & FileAttributes.ReparsePoint) != 0;
    }
    catch (Exception) { return true; }
}

// Pasta de confiança: existe, não é link, dono Administradores/SYSTEM e nenhuma regra de escrita para outra conta
static bool PastaConfiavel(string pasta)
{
    try
    {
        var info = new DirectoryInfo(pasta);
        if (!info.Exists || (info.Attributes & FileAttributes.ReparsePoint) != 0) return false;
        var admins = Sid(WellKnownSidType.BuiltinAdministratorsSid);
        var sistema = Sid(WellKnownSidType.LocalSystemSid);
        var seguranca = info.GetAccessControl();
        if (seguranca.GetOwner(typeof(SecurityIdentifier)) is not SecurityIdentifier dono || (!dono.Equals(admins) && !dono.Equals(sistema))) return false;
        const FileSystemRights escrita = FileSystemRights.WriteData | FileSystemRights.AppendData | FileSystemRights.WriteExtendedAttributes
            | FileSystemRights.WriteAttributes | FileSystemRights.Delete | FileSystemRights.DeleteSubdirectoriesAndFiles
            | FileSystemRights.ChangePermissions | FileSystemRights.TakeOwnership;
        foreach (FileSystemAccessRule regra in seguranca.GetAccessRules(true, true, typeof(SecurityIdentifier)))
        {
            if (regra.AccessControlType != AccessControlType.Allow || (regra.FileSystemRights & escrita) == 0) continue;
            if (regra.IdentityReference is not SecurityIdentifier quem || (!quem.Equals(admins) && !quem.Equals(sistema))) return false;
        }
        return true;
    }
    catch (Exception) { return false; }
}

// PREMISSA: o token elevado de administrador pode definir o dono como o grupo Administradores ao criar a pasta. Conferir numa VM Windows.
static bool GarantirPasta(string pasta)
{
    try
    {
        if (!Directory.Exists(pasta) && !File.Exists(pasta))
        {
            var admins = Sid(WellKnownSidType.BuiltinAdministratorsSid);
            var seguranca = new DirectorySecurity();
            seguranca.SetAccessRuleProtection(true, false);
            seguranca.SetOwner(admins);
            var heranca = InheritanceFlags.ContainerInherit | InheritanceFlags.ObjectInherit;
            seguranca.AddAccessRule(new FileSystemAccessRule(admins, FileSystemRights.FullControl, heranca, PropagationFlags.None, AccessControlType.Allow));
            seguranca.AddAccessRule(new FileSystemAccessRule(Sid(WellKnownSidType.LocalSystemSid), FileSystemRights.FullControl, heranca, PropagationFlags.None, AccessControlType.Allow));
            seguranca.AddAccessRule(new FileSystemAccessRule(Sid(WellKnownSidType.BuiltinUsersSid), FileSystemRights.ReadAndExecute, heranca, PropagationFlags.None, AccessControlType.Allow));
            new DirectoryInfo(pasta).Create(seguranca);
        }
        return PastaConfiavel(pasta);
    }
    catch (Exception) { return false; }
}

var raiz = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), "OtimizaAi");
var pasta = Path.Combine(raiz, "sensores");
if (!GarantirPasta(raiz) || !GarantirPasta(pasta))
{
    Console.Error.WriteLine("erro_troca: pasta de troca ausente, com link, de outro dono ou com escrita para outros");
    return 65;
}
var saida = Path.Combine(pasta, "sensores.json");

static bool TrocaSegura(string saida) => !ComLink(saida) && !ComLink(saida + ".tmp");

// O app é o otimizaai.exe da pasta de instalação (a pasta acima de sensores-helper\), conferido pelo caminho da imagem
var pastaDoAuxiliar = Path.GetDirectoryName(Environment.ProcessPath);
var pastaDaInstalacao = pastaDoAuxiliar is null ? null : Path.GetDirectoryName(pastaDoAuxiliar);
if (pastaDaInstalacao is null)
{
    Console.Error.WriteLine("erro_troca: pasta de instalação desconhecida");
    return 65;
}
var exeDoApp = Path.GetFullPath(Path.Combine(pastaDaInstalacao, "otimizaai.exe"));

static bool AppVivo(string exeDoApp)
{
    foreach (var p in Process.GetProcessesByName("otimizaai"))
    {
        using (p)
        {
            try
            {
                var imagem = p.MainModule?.FileName;
                if (imagem is not null && string.Equals(Path.GetFullPath(imagem), exeDoApp, StringComparison.OrdinalIgnoreCase)) return true;
            }
            catch (Exception) { }
        }
    }
    return false;
}

var pc = new Computer { IsCpuEnabled = true, IsGpuEnabled = true };
try { pc.Open(); }
catch (Exception e) { Console.Error.WriteLine($"erro_abrir: {e.Message}"); return 2; }

static float? Maior(IHardware hw, params string[] preferidos)
{
    var temps = hw.Sensors.Where(s => s.SensorType == SensorType.Temperature && s.Value is > 0 and < 150).ToList();
    foreach (var nome in preferidos)
    {
        var s = temps.FirstOrDefault(t => t.Name.Contains(nome, StringComparison.OrdinalIgnoreCase));
        if (s?.Value is float v) return v;
    }
    return temps.Count > 0 ? temps.Max(t => t.Value!.Value) : null;
}

static void Atualizar(IHardware hw) { hw.Update(); foreach (var sub in hw.SubHardware) Atualizar(sub); }

// Arquivo temporário novo (CreateNew, sem seguir link plantado) e rename sobre o destino: o app nunca lê meio JSON
static void Gravar(string saida, string json)
{
    var tmp = saida + ".tmp";
    if (!TrocaSegura(saida)) return;
    try
    {
        File.Delete(tmp);
        using (var fs = new FileStream(tmp, FileMode.CreateNew, FileAccess.Write))
        using (var w = new StreamWriter(fs)) w.Write(json);
        File.Move(tmp, saida, true);
    }
    catch (IOException) { }
    catch (UnauthorizedAccessException) { }
}

try
{
    var semApp = Stopwatch.StartNew();
    while (true)
    {
        if (AppVivo(exeDoApp)) semApp.Restart();
        else if (semApp.Elapsed >= TimeSpan.FromSeconds(3)) break;

        float? cpu = null, gpu = null;
        foreach (var hw in pc.Hardware)
        {
            Atualizar(hw);
            if (hw.HardwareType == HardwareType.Cpu) cpu ??= Maior(hw, "Package", "Tctl", "Core Max");
            else if (hw.HardwareType is HardwareType.GpuNvidia or HardwareType.GpuAmd or HardwareType.GpuIntel)
                gpu ??= Maior(hw, "GPU Core", "Core");
        }
        var campos = new List<string>();
        if (cpu is float c) campos.Add($"\"cpu_temp\":{c.ToString("0.0", CultureInfo.InvariantCulture)}");
        if (gpu is float g) campos.Add($"\"gpu_temp\":{g.ToString("0.0", CultureInfo.InvariantCulture)}");
        Gravar(saida, "{" + string.Join(",", campos) + "}");
        Thread.Sleep(1000);
    }
}
finally
{
    pc.Close();
    try { if (TrocaSegura(saida)) File.Delete(saida); } catch (IOException) { } catch (UnauthorizedAccessException) { }
}
return 0;
