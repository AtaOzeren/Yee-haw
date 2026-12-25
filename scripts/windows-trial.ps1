#requires -Version 5.1

# Stage 1 of WINDOWS_PLAN.md: does Claude Desktop accept that its data folder is switched?
# A throwaway trial, not part of Yee-haw; it goes away together with the plan. It talks to its
# one user in Turkish.
#
#   powershell -ExecutionPolicy Bypass -File scripts\windows-trial.ps1 <job>
#
#   status     show what the trial would work with; changes nothing of Claude's
#   run        back up, then try the switch step by step
#   restore    put the original data folder back; with -FromBackup, from the backup copy
#   quit       close Claude and open it again; touches no folder
#   heartbeat  run in Claude's own terminal before `run`: do processes outlive Claude?
#
# Folders are only ever renamed or copied, never deleted, and Claude is never killed.

param(
    [ValidateSet('status', 'run', 'restore', 'quit', 'heartbeat')]
    [string]$Job = 'status',
    [switch]$FromBackup
)

Set-StrictMode -Version 3
$ErrorActionPreference = 'Stop'

$PackageNames = 'Claude', 'AnthropicPBC.Claude'
$QuitWaitSeconds = 20
$AskWaitSeconds = 180
$StartWaitSeconds = 60
$RenameWaitSeconds = 10
$SwitchRounds = 3

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using FileTime = System.Runtime.InteropServices.ComTypes.FILETIME;

public static class TrialNative
{
    [StructLayout(LayoutKind.Sequential)]
    struct UniqueProcess { public int Id; public FileTime Started; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ProcessInfo
    {
        public UniqueProcess Process;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string AppName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string ServiceName;
        public int Type;
        public uint Status;
        public uint Session;
        [MarshalAs(UnmanagedType.Bool)] public bool Restartable;
    }

    const int MoreData = 234;

    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmStartSession(out uint session, int flags, StringBuilder key);
    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmRegisterResources(uint session, uint fileCount, string[] files,
        uint processCount, UniqueProcess[] processes, uint serviceCount, string[] services);
    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmGetList(uint session, out uint needed, ref uint count,
        [In, Out] ProcessInfo[] list, ref uint rebootReasons);
    [DllImport("rstrtmgr.dll")]
    static extern int RmShutdown(uint session, uint flags, IntPtr progress);
    [DllImport("rstrtmgr.dll")]
    static extern int RmEndSession(uint session);

    static void Check(int code, string action)
    {
        if (code != 0) throw new InvalidOperationException(action + ": Windows error " + code);
    }

    /// Asks the processes to end the way an installer does, without force. Returns 0 on success.
    public static int AskToEnd(int[] ids)
    {
        var processes = new List<UniqueProcess>();
        foreach (var id in ids)
        {
            try
            {
                long started = Process.GetProcessById(id).StartTime.ToFileTimeUtc();
                processes.Add(new UniqueProcess
                {
                    Id = id,
                    Started = new FileTime
                    {
                        dwLowDateTime = unchecked((int)(started & 0xFFFFFFFF)),
                        dwHighDateTime = (int)(started >> 32)
                    }
                });
            }
            catch (ArgumentException) { } // It has ended already.
        }
        if (processes.Count == 0) return 0;
        uint session;
        Check(RmStartSession(out session, 0, new StringBuilder(64)), "RmStartSession");
        try
        {
            Check(RmRegisterResources(session, 0, null, (uint)processes.Count,
                processes.ToArray(), 0, null), "RmRegisterResources");
            return RmShutdown(session, 0, IntPtr.Zero);
        }
        finally { RmEndSession(session); }
    }

    /// Names of the programs and services that have any of the files open.
    public static string[] Holders(string[] files)
    {
        var names = new List<string>();
        if (files.Length == 0) return names.ToArray();
        uint session;
        Check(RmStartSession(out session, 0, new StringBuilder(64)), "RmStartSession");
        try
        {
            Check(RmRegisterResources(session, (uint)files.Length, files, 0, null, 0, null),
                "RmRegisterResources");
            uint needed, count = 0, reasons = 0;
            int code = RmGetList(session, out needed, ref count, null, ref reasons);
            if (code != MoreData) { Check(code, "RmGetList"); return names.ToArray(); }
            count = needed + 8;
            var list = new ProcessInfo[count];
            Check(RmGetList(session, out needed, ref count, list, ref reasons), "RmGetList");
            for (int i = 0; i < count; i++)
                names.Add(list[i].AppName + " (pid " + list[i].Process.Id + ")");
        }
        finally { RmEndSession(session); }
        return names.ToArray();
    }
}
'@

# --- Where things are ----------------------------------------------------------------------------

function Get-Place {
    $package = $PackageNames | ForEach-Object { Get-AppxPackage -Name $_ } | Select-Object -First 1
    if (-not $package) {
        throw 'Claude Desktop paket (MSIX) olarak kurulu değil; bu deneme yalnızca o kurulum için.'
    }
    $family = $package.PackageFamilyName
    $data = Join-Path $env:LOCALAPPDATA "Claude-Data\$($family.ToLowerInvariant())"
    $trial = Join-Path $HOME 'yeehaw-trial'
    @{
        Family         = $family
        # The version in the middle changes with every update, even while the trial runs.
        ProgramPattern = "*\WindowsApps\$($package.Name)_*__$($package.PublisherId)\*"
        Data           = $data
        PackageRoaming = Join-Path $env:LOCALAPPDATA "Packages\$family\LocalCache\Roaming"
        Trial          = $trial
        # The user's own folder while something else is in its place. If it exists, the trial is
        # not finished; nothing else has to be remembered between runs.
        Original       = Join-Path $trial 'parked\original'
        Second         = Join-Path $trial 'parked\second'
        Results        = Join-Path $trial 'results.txt'
        LoginFiles     = @((Join-Path $HOME '.claude.json'), (Join-Path $HOME '.claude\.credentials.json'))
    }
}

function Test-DesktopProgram([string]$Path) {
    if (-not $Path) { return $false }
    # Claude's virtual machine service always runs, and does not end with Claude.
    if ((Split-Path -Leaf $Path) -eq 'cowork-svc.exe') { return $false }
    if ($Path -like $Place.ProgramPattern) { return $true }
    # Claude Desktop runs its own copy of Claude Code from inside its data folder.
    foreach ($folder in $Place.Data, $Place.Original, $Place.Second) {
        if ($Path.StartsWith("$folder\", [StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    $false
}

function Get-DesktopProcess {
    Get-Process | Where-Object { Test-DesktopProgram $_.Path }
}

# --- Talking to the user -------------------------------------------------------------------------

function Write-Step([string]$Text) { Write-Host "`n== $Text" -ForegroundColor Cyan }

function Write-Result([string]$Question, [string]$Text) {
    New-Item -ItemType Directory -Force $Place.Trial | Out-Null
    $line = "[$(Get-Date -Format 'HH:mm:ss')] $Question | $($Text.Replace($HOME, '~'))"
    Add-Content -LiteralPath $Place.Results -Value $line -Encoding UTF8
    Write-Host "   $line" -ForegroundColor DarkGray
}

function Read-Choice([string]$Question, [string[]]$Options) {
    Write-Host "`n$Question" -ForegroundColor Yellow
    for ($i = 0; $i -lt $Options.Count; $i++) { Write-Host "  $($i + 1)) $($Options[$i])" }
    while ($true) {
        $answer = 0
        if ([int]::TryParse((Read-Host 'Numara'), [ref]$answer) -and
            $answer -ge 1 -and $answer -le $Options.Count) { return $answer }
    }
}

function Confirm-Next([string]$Question) {
    if ((Read-Choice $Question @('Evet, devam et', 'Hayır, burada bitir')) -ne 1) {
        throw [OperationCanceledException]::new('Deneme isteğinle durduruldu.')
    }
}

# --- Guards --------------------------------------------------------------------------------------

# Windows quietly moves what Claude's processes write to AppData into Claude's package. They carry
# no other mark of the package, so an empty folder is made, looked for there, and removed again.
function Test-Redirected {
    $name = "yeehaw-probe-$([guid]::NewGuid().ToString('N'))"
    $probe = Join-Path $env:LOCALAPPDATA $name
    New-Item -ItemType Directory $probe | Out-Null
    try { Test-Path -LiteralPath (Join-Path (Split-Path -Parent $Place.PackageRoaming) "Local\$name") }
    finally { [IO.Directory]::Delete($probe) }
}

function Test-InsideClaude {
    if (Test-Redirected) { return $true }
    $processes = @{}
    Get-CimInstance Win32_Process | ForEach-Object { $processes[[int]$_.ProcessId] = $_ }
    $current = $processes[$PID]
    while ($current) {
        $parent = $processes[[int]$current.ParentProcessId]
        # Windows reuses process numbers: a "parent" younger than its child is another program.
        if (-not $parent -or $parent.ProcessId -eq $current.ProcessId -or
            $parent.CreationDate -gt $current.CreationDate) { return $false }
        if (Test-DesktopProgram $parent.ExecutablePath) { return $true }
        $current = $parent
    }
    $false
}

function Assert-SafeTerminal {
    if (Test-InsideClaude) {
        throw 'Bu terminal Claude''a ait; Claude kapanınca deneme yarıda kalır. Başlat menüsünden Terminal''i açıp orada çalıştır.'
    }
    $user = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if ($user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Bu terminal yönetici olarak açık. Normal bir Terminal penceresinde çalıştır.'
    }
}

# --- Claude --------------------------------------------------------------------------------------

function Wait-Quit([int]$Seconds) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (@(Get-DesktopProcess).Count -gt 0) {
        if ($clock.Elapsed.TotalSeconds -ge $Seconds) { return $false }
        Start-Sleep -Milliseconds 250
    }
    $true
}

# Claude quits by itself when Windows asks it to, but Windows turns the whole request down when it
# also names Claude's helper processes, which have no window. Closing the window only hides Claude.
function Get-MainProcess {
    Get-CimInstance Win32_Process -Filter "Name='claude.exe'" |
        Where-Object { $_.ExecutablePath -like $Place.ProgramPattern -and $_.CommandLine -notmatch ' --type=' }
}

function Stop-Claude {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $running = @(Get-DesktopProcess).Count
    if ($running -eq 0) { return }
    Write-Host "   Claude kapatılıyor ($running süreç)..."

    $code = [TrialNative]::AskToEnd(@(Get-MainProcess | ForEach-Object { [int]$_.ProcessId }))
    $way = "Restart Manager, yalnızca ana süreç (kod $code)"
    if (-not (Wait-Quit $QuitWaitSeconds)) {
        Write-Host "`nClaude kendiliğinden kapanmadı. Saatin yanındaki Claude ikonuna sağ tıkla, Quit'i seç." -ForegroundColor Yellow
        $way += '; yetmedi, kullanıcı tepsiden kapattı'
        if (-not (Wait-Quit $AskWaitSeconds)) {
            $left = @(Get-DesktopProcess | ForEach-Object { "$($_.ProcessName) (pid $($_.Id))" }) -join ', '
            throw "Claude hâlâ çalışıyor: $left"
        }
    }
    Write-Result 'S1 kapatma' ('{0}; {1:n1} sn' -f $way, $clock.Elapsed.TotalSeconds)
}

function Start-Claude {
    Write-Host '   Claude açılıyor...'
    Start-Process explorer.exe "shell:AppsFolder\$($Place.Family)!Claude"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (@(Get-DesktopProcess).Count -eq 0) {
        if ($clock.Elapsed.TotalSeconds -ge $StartWaitSeconds) {
            Write-Host 'Claude açılmadı; Başlat menüsünden kendin aç.' -ForegroundColor Yellow
            return
        }
        Start-Sleep -Milliseconds 250
    }
}

# --- Folders -------------------------------------------------------------------------------------

function Get-FileList([string]$Folder) {
    Get-ChildItem -LiteralPath $Folder -Recurse -Force -File
}

function Move-Folder([string]$From, [string]$To) {
    if (Test-Path -LiteralPath $To) { throw "$To zaten var; üzerine yazılmadı." }
    New-Item -ItemType Directory -Force (Split-Path -Parent $To) | Out-Null
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $tries = 0
    while ($true) {
        $tries++
        try {
            # A pure rename: unlike Move-Item, it never falls back to copying and deleting.
            [IO.Directory]::Move($From, $To)
            Write-Result 'S2 ad değiştirme' ('{0} -> {1}; {2} deneme, {3:n0} ms' -f $From, $To, $tries, $clock.Elapsed.TotalMilliseconds)
            return
        } catch {
            if ($clock.Elapsed.TotalSeconds -ge $RenameWaitSeconds) {
                $holders = @([TrialNative]::Holders(@(Get-FileList $From | ForEach-Object { $_.FullName })))
                $who = if ($holders.Count) { $holders -join ', ' } else { 'bulunamadı' }
                Write-Result 'S2 ad değiştirme' "BAŞARISIZ: $From; dosyaları tutan: $who"
                throw
            }
            Start-Sleep -Milliseconds 250
        }
    }
}

function Get-FolderNumber([string]$Folder) {
    if ("$(fsutil.exe file queryFileID $Folder)" -match '0x([0-9a-fA-F]+)') {
        # NTFS uses the last 64 bits; that is the number Claude writes down.
        return [Convert]::ToUInt64($Matches[1].PadLeft(16, '0').Substring([Math]::Max(0, $Matches[1].Length - 16)), 16)
    }
}

function Write-Snapshot([string]$When) {
    if (-not (Test-Path -LiteralPath $Place.Data)) { Write-Result 'Durum' "$When; veri klasörü yok"; return }
    $entries = @(Get-ChildItem -LiteralPath $Place.Data -Force).Count
    $package = @((Get-Acl -LiteralPath $Place.Data).Access | Where-Object { "$($_.IdentityReference)" -like 'S-1-15-3-*' }).Count -gt 0
    $record = Join-Path $Place.PackageRoaming ".user-data-ids.$($Place.Family.ToLowerInvariant())"
    $known = 'kayıt yok'
    if (Test-Path -LiteralPath $record) {
        $child = (Get-Content -LiteralPath $record -Raw | ConvertFrom-Json).child
        $known = if ([uint64]$child -eq (Get-FolderNumber $Place.Data)) { 'bu klasör' } else { 'başka klasör' }
    }
    $markers = @($Place.PackageRoaming, (Join-Path $Place.PackageRoaming 'Claude') |
        Where-Object { Test-Path -LiteralPath $_ } |
        ForEach-Object { Get-ChildItem -LiteralPath $_ -Force -Filter '.user-data-*' } |
        ForEach-Object { $_.Name -replace '^\.user-data-([a-z]+)\..*$', '$1' }) -join ', '
    Write-Result 'Durum' "$When; içinde $entries öğe; paket izni: $package; Claude'un kaydı: $known; işaretler: $markers"
}

function Get-Fingerprint([string]$Folder) {
    $prefix = (Get-Item -LiteralPath $Folder -Force).FullName.Length + 1
    $files = @{}
    Get-FileList $Folder | ForEach-Object {
        $files[$_.FullName.Substring($prefix)] = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
    }
    $files
}

function Assert-SameContent([string]$First, [string]$Second) {
    $a = Get-Fingerprint $First
    $b = Get-Fingerprint $Second
    $different = @($a.Keys | Where-Object { $b[$_] -ne $a[$_] }).Count
    if ($different -gt 0 -or $a.Count -ne $b.Count) {
        throw "Kopya aslıyla aynı değil ($($a.Count) dosyaya karşı $($b.Count); farklı: $different)."
    }
    $a.Count
}

function Copy-Folder([string]$From, [string]$To) {
    robocopy.exe $From $To /E /COPY:DATS /DCOPY:DAT /R:2 /W:1 /MT:8 /NP /NFL /NDL /NJH /NJS | Out-Null
    # Below 8, robocopy's exit codes say what was copied; from 8 on, that something failed.
    if ($LASTEXITCODE -ge 8) { throw "Kopyalama başarısız (robocopy kodu $LASTEXITCODE)." }
    Assert-SameContent $From $To
}

function Get-VerifiedBackup {
    if (-not (Test-Path -LiteralPath $Place.Trial)) { return }
    Get-ChildItem -LiteralPath $Place.Trial -Directory -Filter 'backup-*' |
        Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'verified.txt') } |
        Sort-Object Name -Descending | Select-Object -First 1
}

function New-Backup {
    $size = (Get-FileList $Place.Data | Measure-Object Length -Sum).Sum
    $free = (Get-PSDrive (Split-Path -Qualifier $HOME).TrimEnd(':')).Free
    if ($free -lt 2 * $size) { throw 'Yedek için diskte yeterli yer yok.' }
    $folder = Join-Path $Place.Trial "backup-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    New-Item -ItemType Directory -Force $folder | Out-Null
    $count = Copy-Folder $Place.Data (Join-Path $folder 'desktop')
    foreach ($file in $Place.LoginFiles) {
        if (-not (Test-Path -LiteralPath $file)) { continue }
        $copy = Join-Path $folder (Split-Path -Leaf $file)
        Copy-Item -LiteralPath $file -Destination $copy
        if ((Get-FileHash -LiteralPath $file).Hash -ne (Get-FileHash -LiteralPath $copy).Hash) {
            throw "$file kopyalanırken değişti; yeniden dene."
        }
    }
    Set-Content -LiteralPath (Join-Path $folder 'verified.txt') -Value "$count" -Encoding UTF8
    Write-Result 'Yedek' ('{0}; {1} dosya, {2:n2} GB, doğrulandı' -f $folder, $count, ($size / 1GB))
}

# Whatever is in the original's place is kept, never overwritten.
function Restore-Original {
    if (Test-Path -LiteralPath $Place.Data) {
        $aside = $Place.Second
        if (Test-Path -LiteralPath $aside) { $aside = Join-Path $Place.Trial "parked\aside-$(Get-Date -Format 'yyyyMMdd-HHmmss')" }
        Move-Folder $Place.Data $aside
    }
    Move-Folder $Place.Original $Place.Data
}

function Use-Second {
    Move-Folder $Place.Data $Place.Original
    Move-Folder $Place.Second $Place.Data
}

# --- The trial -----------------------------------------------------------------------------------

function Read-Login([string]$Question, [string]$When, [int]$Expected) {
    $options = 'İlk hesabım açık', 'İkinci hesabım açık', 'Giriş ekranı var', 'Hata ya da başka bir şey var'
    $answer = Read-Choice $When $options
    $note = if ($answer -eq 4) { ': ' + (Read-Host 'Ne görüyorsun? (kısaca)') } else { '' }
    $verdict = if ($answer -eq $Expected) { 'BEKLENEN' } else { 'BEKLENMEYEN' }
    Write-Result $Question "$verdict; $($options[$answer - 1])$note"
    $answer
}

function Assert-Login([string]$Question, [string]$When, [int]$Expected) {
    if ((Read-Login $Question $When $Expected) -ne $Expected) {
        throw 'Claude beklenen hesapla açılmadı. Deneme burada durdu; sonuç plandaki B planını gösteriyor.'
    }
}

function Test-Roundtrip {
    Write-Step '2/4 Klasör gidip aynen geri geliyor'
    Move-Folder $Place.Data $Place.Original
    Move-Folder $Place.Original $Place.Data
    Write-Snapshot 'gidip geldikten sonra'
    Start-Claude
    Assert-Login 'S3 gidip gelme' 'Claude açılınca bak: hangi hesap açık?' 1
    Write-Snapshot 'Claude açıkken'
}

# Returns whether a second account is logged in now.
function Test-NewFolder {
    Write-Step '3/4 Yerine boş bir klasör geliyor'
    Confirm-Next 'Claude kapanıp boş bir klasörle açılacak. İlk hesabının klasörü kenarda duracak. Devam edeyim mi?'
    Stop-Claude
    Move-Folder $Place.Data $Place.Original
    New-Item -ItemType Directory $Place.Data | Out-Null
    Write-Snapshot 'boş klasör, Claude kapalıyken'
    Start-Claude
    $seen = Read-Login 'S4 boş klasör' 'Claude açılınca bak: ne görüyorsun?' 3
    Write-Snapshot 'boş klasörle, Claude açıkken'
    $second = $false
    if ($seen -eq 3) {
        $second = (Read-Choice 'İkinci bir Claude hesabın varsa şimdi onunla giriş yap, sonra seç:' @(
                'İkinci hesabımla giriş yaptım', 'İkinci hesabım yok ya da şimdi istemiyorum')) -eq 1
    }
    Stop-Claude
    Restore-Original
    Start-Claude
    Assert-Login 'S4 geri dönüş' 'İlk klasörün geri geldi. Claude açılınca bak: hangi hesap açık?' 1
    Write-Snapshot 'ilk klasör geri geldikten sonra'
    $second
}

function Test-Switching {
    Write-Step "4/4 İki hesap arasında $SwitchRounds kez gidip gelme"
    Confirm-Next "Claude $($SwitchRounds * 2) kez kapanıp açılacak; her seferinde hangi hesabın açık olduğunu soracağım. Devam edeyim mi?"
    foreach ($round in 1..$SwitchRounds) {
        Stop-Claude
        Use-Second
        Start-Claude
        Assert-Login 'S6 gidip gelme' "$round. tur, ikinci hesap: hangi hesap açık?" 2
        Stop-Claude
        Restore-Original
        Start-Claude
        Assert-Login 'S6 gidip gelme' "$round. tur, ilk hesap: hangi hesap açık?" 1
    }
    Write-Snapshot 'bütün turlardan sonra'
}

function Write-Survivors {
    $logs = @(Get-ChildItem -LiteralPath $Place.Trial -Filter 'heartbeat-*.txt' -ErrorAction SilentlyContinue)
    if ($logs.Count -eq 0) { Write-Result 'S8 ayrılmış süreç' 'ölçülmedi (heartbeat çalıştırılmamış)'; return }
    $quit = Get-Date
    Start-Sleep -Seconds 6
    foreach ($log in $logs) {
        $log.Refresh()
        $state = if ($log.LastWriteTime -gt $quit) { 'Claude kapandıktan sonra yaşıyor' } else { 'Claude ile birlikte bitti' }
        Write-Result 'S8 ayrılmış süreç' "$($log.BaseName -replace '^heartbeat-', ''): $state"
    }
}

function Write-Cowork {
    $service = Get-Service CoworkVMService -ErrorAction SilentlyContinue
    $state = if ($service) { "$($service.Status)" } else { 'yok' }
    $machine = @(Get-ChildItem -LiteralPath $Place.Data -Directory -Force | Where-Object { $_.Name -like '*vm*' }).Count -gt 0
    Write-Result 'S7 Cowork' "servis: $state; bu klasörde sanal makine: $machine"
}

function Invoke-Trial {
    Assert-SafeTerminal
    if (Test-Path -LiteralPath $Place.Original) { throw 'Önceki deneme yarım kalmış. Önce restore işini çalıştır.' }
    if (-not (Test-Path -LiteralPath $Place.Data)) { throw "Claude'un veri klasörü beklenen yerde değil: $($Place.Data)" }

    Write-Host 'Bu deneme Claude Desktop''ı birkaç kez kapatıp açar. Claude''daki işlerini bitir, açık oturumlarını kaydet.'
    Write-Host 'Deneme sürerken Claude''u kendin açma; ben açacağım.'
    Confirm-Next 'Hazır mısın?'
    if (Test-Path -LiteralPath $Place.Second) {
        Move-Folder $Place.Second (Join-Path $Place.Trial "parked\earlier-$(Get-Date -Format 'yyyyMMdd-HHmmss')")
    }

    try {
        Write-Step '1/4 Claude kapanıyor ve yedek alınıyor'
        Write-Snapshot 'başlangıç, Claude açıkken'
        Write-Cowork
        Stop-Claude
        Write-Survivors
        New-Backup
        Test-Roundtrip
        if (Test-NewFolder) { Test-Switching } else { Write-Result 'S6 gidip gelme' 'ölçülmedi (ikinci hesap yok)' }
        Write-Result 'Sonuç' 'deneme sonuna kadar gitti'
        Write-Host "`nBitti. İlk hesabın yerinde. Sonuçlar: $($Place.Results)" -ForegroundColor Green
        Write-Host "Yedek ve varsa ikinci hesabın klasörü burada, hiçbiri silinmedi: $($Place.Trial)"
    } catch {
        Write-Result 'Sonuç' "yarıda kaldı: $($_.Exception.Message)"
        Write-Host "`n$($_.Exception.Message)" -ForegroundColor Red
        if (Test-Path -LiteralPath $Place.Original) {
            Write-Host 'İlk klasörün geri konuyor...'
            Stop-Claude
            Restore-Original
        }
        if (@(Get-DesktopProcess).Count -eq 0) { Start-Claude }
        Write-Host "İlk klasörün yerinde. Sonuçlar: $($Place.Results)"
    } finally {
        # Also reached with Ctrl+C, when the steps above may not have run.
        if (Test-Path -LiteralPath $Place.Original) {
            Write-Host "`nDİKKAT: ilk klasörün hâlâ kenarda ($($Place.Original))." -ForegroundColor Red
            Write-Host 'Claude''u açmadan şunu çalıştır:' -ForegroundColor Red
            Write-Host "powershell -ExecutionPolicy Bypass -File `"$PSCommandPath`" restore"
        }
    }
}

function Invoke-Restore {
    Assert-SafeTerminal
    if ($FromBackup) {
        $backup = Get-VerifiedBackup
        if (-not $backup) { throw 'Doğrulanmış yedek yok.' }
        if (Test-Path -LiteralPath $Place.Original) { throw 'İlk klasörün kenarda duruyor; yedeğe gerek yok. restore işini -FromBackup olmadan çalıştır.' }
        Confirm-Next "$($backup.Name) yedeği geri konacak; şimdiki klasör kenara alınacak, silinmeyecek. Devam edeyim mi?"
        Stop-Claude
        if (Test-Path -LiteralPath $Place.Data) {
            Move-Folder $Place.Data (Join-Path $Place.Trial "parked\aside-$(Get-Date -Format 'yyyyMMdd-HHmmss')")
        }
        [void](Copy-Folder (Join-Path $backup.FullName 'desktop') $Place.Data)
        Write-Result 'Geri yükleme' "yedekten: $($backup.Name)"
        Write-Host "Claude Code giriş dosyalarına bu deneme hiç dokunmaz; yedekleri burada: $($backup.FullName)"
    } elseif (Test-Path -LiteralPath $Place.Original) {
        Stop-Claude
        Restore-Original
        Write-Result 'Geri yükleme' 'ilk klasör yerine kondu'
    } else {
        Write-Host 'İlk klasörün zaten yerinde; yapılacak bir şey yok.' -ForegroundColor Green
        return
    }
    Start-Claude
    Write-Host 'Bitti.' -ForegroundColor Green
}

function Invoke-Quit {
    Assert-SafeTerminal
    Confirm-Next 'Claude kapanıp yeniden açılacak; klasörlere dokunulmayacak. Hazır mısın?'
    Stop-Claude
    Start-Claude
    Write-Host 'Bitti.' -ForegroundColor Green
}

function Show-Status {
    $backup = Get-VerifiedBackup
    [pscustomobject]@{
        'Claude paketi'           = $Place.Family
        'Veri klasörü'            = $Place.Data
        'Veri klasörü var'        = Test-Path -LiteralPath $Place.Data
        'Çalışan Claude süreci'   = @(Get-DesktopProcess).Count
        'Bu terminal Claude''un'  = Test-InsideClaude
        'İlk klasör kenarda'      = Test-Path -LiteralPath $Place.Original
        'Doğrulanmış son yedek'   = if ($backup) { $backup.Name } else { 'yok' }
    } | Format-List
}

# Two ways to start a process that should survive Claude: as a plain child, and through WMI,
# where Windows itself is the parent.
function Start-Heartbeat {
    New-Item -ItemType Directory -Force $Place.Trial | Out-Null
    foreach ($way in 'start-process', 'wmi') {
        $log = Join-Path $Place.Trial "heartbeat-$way.txt"
        $loop = "1..600 | ForEach-Object { Set-Content -LiteralPath '$($log.Replace("'", "''"))' -Value (Get-Date -Format o); Start-Sleep 2 }"
        $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($loop))
        $arguments = "-NoProfile -WindowStyle Hidden -EncodedCommand $encoded"
        if ($way -eq 'wmi') {
            $started = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "powershell.exe $arguments" }
            if ($started.ReturnValue -ne 0) { throw "WMI süreci başlatamadı (kod $($started.ReturnValue))." }
        } else {
            Start-Process powershell.exe $arguments -WindowStyle Hidden
        }
    }
    Write-Host 'İki deneme süreci başladı; 20 dakika sonra kendileri biter. Şimdi Başlat menüsünden Terminal açıp run işini çalıştır.'
}

# Loading the file with a dot gives its functions without running anything.
if ($MyInvocation.InvocationName -eq '.') { return }

$Place = Get-Place
switch ($Job) {
    'status' { Show-Status }
    'run' { Invoke-Trial }
    'restore' { Invoke-Restore }
    'quit' { Invoke-Quit }
    'heartbeat' { Start-Heartbeat }
}
