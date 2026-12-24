// sensores-helper (D-090, RN30): só lê. Chamado só pelo app, com 3 argumentos fixos (nunca vindos da tela):
//   sensores-helper <arquivo de saída> <arquivo "parar"> <PID do app>
// Roda elevado (ShellExecute/UAC não permite ligar pipes), então a troca é por arquivos na pasta de dados do app:
// grava o JSON por rename atômico a cada segundo; encerra se o arquivo "parar" existir OU se o app morrer;
// remove o arquivo de saída ao sair. Formato: {"cpu_temp":55.0,"gpu_temp":48.0}
// (campo ausente = sensor não entregou; nunca 0 inventado).
// Códigos de saída: 0 normal, 2 a biblioteca/driver não abriu, 64 argumentos inválidos.
using System.Diagnostics;
using System.Globalization;
using LibreHardwareMonitor.Hardware;

if (args.Length != 3 || !int.TryParse(args[2], NumberStyles.None, CultureInfo.InvariantCulture, out var pidApp)
    || !Path.IsPathRooted(args[0]) || !Path.IsPathRooted(args[1]))
{
    Console.Error.WriteLine("uso: sensores-helper <saida> <parar> <pid>");
    return 64;
}
var saida = args[0];
var parar = args[1];

// Processo elevado nunca segue link: pasta de troca e arquivos (saída, .tmp, parar) não podem ser ponto de reanálise
// (junction/symlink), senão um processo comum redirecionaria a escrita ou a remoção para outro lugar. Erro na checagem = recusa.
static bool ComLink(string caminho)
{
    try
    {
        if (!File.Exists(caminho) && !Directory.Exists(caminho)) return false;
        return (File.GetAttributes(caminho) & FileAttributes.ReparsePoint) != 0;
    }
    catch (Exception) { return true; }
}

static bool TrocaSegura(string saida, string parar)
{
    var pasta = Path.GetDirectoryName(saida);
    return pasta is not null && pasta == Path.GetDirectoryName(parar)
        && !ComLink(pasta) && !ComLink(saida) && !ComLink(saida + ".tmp") && !ComLink(parar);
}

if (!TrocaSegura(saida, parar))
{
    Console.Error.WriteLine("erro_troca: pasta ou arquivo de troca com link, ou em pastas diferentes");
    return 65;
}

// "parar" já existe: o dono desativou enquanto o UAC estava aberto. Sai sem carregar driver.
if (File.Exists(parar)) return 0;

var pc = new Computer { IsCpuEnabled = true, IsGpuEnabled = true };
try { pc.Open(); }
catch (Exception e) { Console.Error.WriteLine($"erro_abrir: {e.Message}"); return 2; }

static bool AppVivo(int pid)
{
    try { using var p = Process.GetProcessById(pid); return !p.HasExited; }
    catch (ArgumentException) { return false; }
    catch (InvalidOperationException) { return false; }
}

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
static void Gravar(string saida, string parar, string json)
{
    var tmp = saida + ".tmp";
    if (!TrocaSegura(saida, parar)) return;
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
    while (!File.Exists(parar) && AppVivo(pidApp))
    {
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
        Gravar(saida, parar, "{" + string.Join(",", campos) + "}");
        Thread.Sleep(1000);
    }
}
finally
{
    pc.Close();
    try { if (TrocaSegura(saida, parar)) File.Delete(saida); } catch (IOException) { } catch (UnauthorizedAccessException) { }
}
return 0;
