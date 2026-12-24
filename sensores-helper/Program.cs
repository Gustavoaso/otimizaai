// sensores-helper (D-090, RN30): só lê. Sem argumentos, sem comando da tela.
// Imprime uma linha JSON por segundo na saída padrão e encerra quando o app
// fecha a entrada padrão (ou morre). Formato:
// {"cpu_temp":55.0,"gpu_temp":48.0}  (campo ausente = sensor não entregou; nunca 0 inventado)
using System.Globalization;
using LibreHardwareMonitor.Hardware;

var pc = new Computer { IsCpuEnabled = true, IsGpuEnabled = true };
try { pc.Open(); }
catch (Exception e) { Console.Error.WriteLine($"erro_abrir: {e.Message}"); return 2; }

var encerrar = new CancellationTokenSource();
_ = Task.Run(() => { while (Console.In.Read() != -1) { } encerrar.Cancel(); });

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

while (!encerrar.IsCancellationRequested)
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
    Console.Out.WriteLine("{" + string.Join(",", campos) + "}");
    Console.Out.Flush();
    try { await Task.Delay(1000, encerrar.Token); } catch (TaskCanceledException) { }
}
pc.Close();
return 0;
