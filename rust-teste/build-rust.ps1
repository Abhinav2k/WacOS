# Build da versão em Rust do WacOS, separada da do C++ (não usa nem mexe no build.cmd, no tools\publicar.ps1 nem em
# bin\). Saída: rust-teste\dist\WacOS-Rust\bin com os mesmos nomes de arquivo do C++, pronta para o instalar-rust.ps1.
#   powershell -File rust-teste\build-rust.ps1 [-SemRecursos] [-Debug]
# Passos: 1) ícones e VERSIONINFO pelo mesmo tools\recursos.ps1 do C++, mas numa pasta própria (target\res), e o rc
# do Windows SDK; 2) cargo build --release (64 bits) com WACOS_RES apontando para lá; 3) a WacOSWindow32.dll (alvo
# i686); 4) copia para dist.
param([switch]$SemRecursos, [switch]$Debug, [switch]$Zip, [string]$Versao)
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot
$repo = Split-Path $aqui -Parent
$res = Join-Path $aqui 'target\res'
$dist = Join-Path $aqui 'dist\WacOS-Rust'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

if (-not $SemRecursos) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repo 'tools\recursos.ps1') -Out $res | Out-Null
    # o rc.exe mais novo do Windows SDK
    $rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]($_.Directory.Parent.Name) } -ErrorAction SilentlyContinue | Select-Object -Last 1
    if (-not $rc) { throw 'rc.exe do Windows SDK não encontrado (instale o Windows 10/11 SDK)' }
    $inc = Join-Path (Split-Path (Split-Path (Split-Path $rc.FullName))) '..\Include'
    $ver = $rc.Directory.Parent.Name
    $incs = @("$inc\$ver\um", "$inc\$ver\shared") | Where-Object { Test-Path $_ }
    Push-Location $res
    try {
        foreach ($f in Get-ChildItem *.rc) {
            $rcArgs = @('/nologo') + ($incs | ForEach-Object { "/i`"$_`"" }) + @("/fo$($f.BaseName).res", $f.Name)
            & $rc.FullName @rcArgs | Out-Null
            if ($LASTEXITCODE) { throw "rc falhou em $($f.Name)" }
        }
    } finally { Pop-Location }
    $env:WACOS_RES = $res
    Write-Host "recursos: $((Get-ChildItem $res -Filter *.res).Count) .res em $res"
} else { Remove-Item Env:WACOS_RES -ErrorAction SilentlyContinue }

Push-Location $aqui
try {
    $perfil = @()
    if (-not $Debug) { $perfil += '--release' }
    & cargo build @perfil --workspace
    if ($LASTEXITCODE) { throw 'cargo build (64 bits) falhou' }
    # as DLLs que entram nos programas dos outros: perfil dll (panic = "unwind", o pânico não derruba o programa)
    $pdll = if ($Debug) { @() } else { @('--profile', 'dll') }
    & cargo build @pdll -p wacos-janelas -p wacos-dialogo
    if ($LASTEXITCODE) { throw 'cargo build das DLLs (64 bits) falhou' }
    & cargo build @pdll --target i686-pc-windows-msvc -p wacos-janelas -p wacos-dialogo
    if ($LASTEXITCODE) { throw 'cargo build da WacOSWindow32.dll falhou' }
} finally { Pop-Location }

$sai = if ($Debug) { 'debug' } else { 'release' }
$sdll = if ($Debug) { 'debug' } else { 'dll' }
$t64 = Join-Path $aqui "target\$sai"
$d64 = Join-Path $aqui "target\$sdll"
$t32 = Join-Path $aqui "target\i686-pc-windows-msvc\$sdll"
$bin = Join-Path $dist 'bin'
New-Item -ItemType Directory -Force $bin | Out-Null
Get-ChildItem $t64 -Filter 'WacOS*.exe' | Copy-Item -Destination $bin -Force
Copy-Item (Join-Path $d64 'WacOSWindow.dll') $bin -Force
Copy-Item (Join-Path $d64 'DialogoMac.dll') $bin -Force
Copy-Item (Join-Path $t32 'WacOSWindow.dll') (Join-Path $bin 'WacOSWindow32.dll') -Force
# o Abrir/Salvar do Mac nos programas de 32 bits (WOW6432Node), como a DialogoMac32.dll do C++
Copy-Item (Join-Path $t32 'DialogoMac.dll') (Join-Path $bin 'DialogoMac32.dll') -Force
# ferramentas de teste à parte (não vão para a instalação)
$ferr = Join-Path $dist 'ferramentas'
New-Item -ItemType Directory -Force $ferr | Out-Null
foreach ($n in 'DialogoTeste', 'BandejaTeste', 'MenuTeste', 'perfil', 'svg2png') { Copy-Item (Join-Path $t64 "$n.exe") $ferr -Force }
# a carregadora do gancho fica a do C++ (determinística, ver memória dll-janelas-build): só é copiada se existir
# (num worktree o bin\ fica só no checkout principal: procura nele também)
$principal = Split-Path (git -C $repo rev-parse --path-format=absolute --git-common-dir) -Parent
foreach ($g in 'WacOSGancho.dll', 'WacOSGancho32.dll') {
    $c = @("$repo\bin\$g", "$principal\bin\$g") | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($c) { Copy-Item $c $bin -Force } else { Write-Warning "sem $g do C++ (rode build.cmd janelas no repositório principal)" }
}
# o pacote como o do C++ (o WacOSSetup ao lado de bin\ instala daqui para %LOCALAPPDATA%\Programs\WacOS-Rust):
# icones\: o repositório não tem tudo (leopard\ e goldengate\ saem do pacote montado no PC), então a base é o
# icones\ da instalação do C++, e o do repositório por cima; sons\ e o cursor também vêm da instalação do C++
# (como no tools\empacotar.ps1). Tudo só lido.
Copy-Item (Join-Path $bin 'WacOSSetup.exe') $dist -Force
$cpp = Join-Path $env:LOCALAPPDATA 'Programs\WacOS'
foreach ($d in @(@("$cpp\icones", 'icones'), @("$repo\icones", 'icones'), @("$principal\icones", 'icones'), @("$cpp\sons", 'sons'), @("$cpp\cursor\Leopard", 'cursor-leopard\Leopard'))) {
    $alvo = Join-Path $dist $d[1]
    if (Test-Path $d[0]) {
        New-Item -ItemType Directory -Force $alvo | Out-Null
        robocopy $d[0] $alvo /E /XO /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    }
}
$sha = (git -C $repo rev-parse --short HEAD).Trim()
# bin\versao.txt como o do publicar.ps1 (versão, commit, data); a versão diz que é a edição em Rust
# -Versao build-N (a release em que o zip vai): o Ajustes da edição em Rust compara com a mais nova do GitHub (issue #326)
$ver = if ($Versao) { $Versao } else { "rust-$sha" }
Set-Content -Encoding utf8 (Join-Path $bin 'versao.txt') @($ver, $sha, (Get-Date -Format 'yyyy-MM-dd HH:mm'))
# -Zip: o pacote como asset da release (WacOS-Rust.zip, o que o WacOSTroca --instalar baixa); as ferramentas de teste ficam de fora
if ($Zip) {
    $z = Join-Path (Split-Path $dist -Parent) 'WacOS-Rust.zip'
    Remove-Item $z -ErrorAction SilentlyContinue
    & tar.exe -a -c -f $z --exclude ferramentas -C $dist .
    Write-Host "zip: $z ($([math]::Round((Get-Item $z).Length / 1MB)) MB)"
}
Write-Host "pronto: $dist"
