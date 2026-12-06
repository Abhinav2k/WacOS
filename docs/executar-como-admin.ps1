# Executar o WacOS como administrador (opcional, desligado por padrão).
#
# Por quê: um jogo ou app aberto como administrador (HoYoPlay/Zenless Zone Zero, por exemplo) não entrega as teclas
# ao Shell quando este roda sem administrador (regra do Windows para ganchos de teclado). Resultado: Alt+Tab e os
# atalhos do WacOS não funcionam sobre ele e aparece o seletor do Windows. Com o Shell elevado funcionam.
#
# O que faz (peça confirmação do UAC uma vez):
#   1. registra a tarefa "WacOS-Admin" (nível mais alto, só abre quando chamada, não começa sozinha)
#   2. liga executar_admin=1 em %APPDATA%\Shell\ajustes.txt
# No próximo login o Windows abre o Shell como sempre; ele vê executar_admin=1, pede a tarefa e a cópia elevada assume.
# Se a tarefa não abrir a cópia em 20 s, o Shell segue sem administrador (nada fica sem Shell).
#
# Desfazer:  .\executar-como-admin.ps1 -Remove     (apaga a tarefa e desliga executar_admin)
# Emergência: abrir o Shell com --sem-admin ignora o ajuste.
#
# Importante: o Shell elevado abre o Finder, os apps e tudo o que ele inicia também como administrador, e arrastar
# arquivos de um app sem administrador para uma janela elevada (e o contrário) não funciona.
param([switch]$Remove, [string]$Bin = "$env:LOCALAPPDATA\Programs\WacOS-Rust\bin")
$ErrorActionPreference = 'Stop'
$eu = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $eu.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $arg = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Bin `"$Bin`"" + $(if ($Remove) { ' -Remove' } else { '' })
    Start-Process powershell.exe -Verb RunAs -ArgumentList $arg
    return
}
$ajustes = Join-Path $env:APPDATA 'Shell\ajustes.txt'
function Set-Ajuste($chave, $valor) {
    $linhas = @(); if (Test-Path $ajustes) { $linhas = @(Get-Content $ajustes -Encoding UTF8) }
    $achou = $false
    $linhas = $linhas | ForEach-Object { if ($_ -match "^$chave=") { $achou = $true; "$chave=$valor" } else { $_ } }
    if (-not $achou) { $linhas += "$chave=$valor" }
    $enc = New-Object System.Text.UTF8Encoding($true)
    [IO.File]::WriteAllText($ajustes, (($linhas -join "`r`n") + "`r`n"), $enc)
}
if ($Remove) {
    Unregister-ScheduledTask -TaskName 'WacOS-Admin' -Confirm:$false -ErrorAction SilentlyContinue
    Set-Ajuste 'executar_admin' '0'
    Write-Output 'WacOS-Admin removida e executar_admin=0.'
    return
}
$exe = Join-Path $Bin 'WacOSShell.exe'
if (-not (Test-Path $exe)) { throw "WacOSShell.exe não encontrado em $Bin" }
$u = "$env:USERDOMAIN\$env:USERNAME"
$acao = New-ScheduledTaskAction -Execute $exe -WorkingDirectory $Bin
$conf = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -Priority 4 -MultipleInstances IgnoreNew
$prin = New-ScheduledTaskPrincipal -UserId $u -LogonType Interactive -RunLevel Highest
Register-ScheduledTask -TaskName 'WacOS-Admin' -Action $acao -Settings $conf -Principal $prin -Force `
    -Description 'Abre o WacOS Shell como administrador (chamada pelo próprio Shell com executar_admin=1)' | Out-Null
Set-Ajuste 'executar_admin' '1'
Write-Output 'WacOS-Admin registrada e executar_admin=1.'
