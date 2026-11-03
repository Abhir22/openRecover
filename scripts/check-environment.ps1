$ErrorActionPreference = 'Continue'
$commands = @('rustc','cargo','node','npm','ng','java','javac','python','go','adb','git','ffmpeg','ffprobe','sqlite3','gcc')
foreach ($name in $commands) {
    $command = Get-Command $name -ErrorAction SilentlyContinue
    [pscustomobject]@{ Tool = $name; Available = [bool]$command; Path = if ($command) { $command.Source } else { $null } }
}

