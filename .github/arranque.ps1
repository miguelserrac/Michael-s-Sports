# Abre el juego en una carpeta vacía, sin nada instalado, y comprueba que sigue vivo y que sirve
# la página del mando. Lo hace dos veces: la segunda, con los archivos que dejó la primera. Con el
# juego abierto intenta abrir otra copia, que no tiene que llegar a servir nada.
$ErrorActionPreference = "Stop"
$folder = Join-Path $env:RUNNER_TEMP "portable"
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item dist/MichaelsPlus.exe $folder
foreach ($round in 1, 2) {
    $game = Start-Process (Join-Path $folder "MichaelsPlus.exe") -WorkingDirectory $folder -PassThru
    $page = $null
    foreach ($k in 1..60) {
        Start-Sleep 1
        if ($game.HasExited) { break }
        try { $page = (Invoke-WebRequest "http://127.0.0.1:7878/" -TimeoutSec 5).Content; break } catch { }
    }
    # Un rato más, para que se cargue la portada.
    if (-not $game.HasExited) { Start-Sleep 12 }
    $second = Start-Process (Join-Path $folder "MichaelsPlus.exe") -WorkingDirectory $folder -PassThru
    Start-Sleep 8
    $twice = $false
    try { Invoke-WebRequest "http://127.0.0.1:7879/" -TimeoutSec 3 | Out-Null; $twice = $true } catch { }
    $second.Refresh()
    "Segunda copia: $(if ($second.HasExited) { "cerrada" } else { "ventana «$($second.MainWindowTitle)»" })"
    if (-not $second.HasExited) { Stop-Process -Id $second.Id -Force; $second.WaitForExit() }
    $died = $game.HasExited
    if (-not $died) { Stop-Process -Id $game.Id -Force; $game.WaitForExit() }
    Get-Content (Join-Path $folder "michaels-plus.log") -ErrorAction SilentlyContinue | Select-Object -Last 40
    if ($died) { throw "El juego se ha cerrado solo (código $($game.ExitCode))" }
    if ($twice) { throw "Se han abierto dos copias del juego a la vez" }
    if (-not $page -or $page -notmatch "Michael's Plus") { throw "No sirve la página del mando" }
    "Vuelta ${round}: arranca y sirve la página."
}
if (-not (Test-Path (Join-Path $folder "michaels-plus.anterior.log"))) { throw "No se guarda el registro anterior" }
