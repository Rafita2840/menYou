# @menyou.title Toggle hidden files
# @menyou.description Shows or hides hidden files in File Explorer
# @menyou.keywords explorer show hide dotfiles

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
$hidden = (Get-ItemProperty -Path $key -Name Hidden -ErrorAction SilentlyContinue).Hidden
Set-ItemProperty -Path $key -Name Hidden -Value $(if ($hidden -eq 1) { 2 } else { 1 }) -Type DWord
# Open Explorer windows pick the change up when they refresh.
$shell = New-Object -ComObject Shell.Application
$shell.Windows() | ForEach-Object { $_.Refresh() }
