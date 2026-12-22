# @menyou.title Toggle dark mode
# @menyou.description Switches Windows and apps between light and dark
# @menyou.keywords theme light dark night

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$light = (Get-ItemProperty -Path $key -Name AppsUseLightTheme -ErrorAction SilentlyContinue).AppsUseLightTheme
$new = if ($light -eq 0) { 1 } else { 0 }
Set-ItemProperty -Path $key -Name AppsUseLightTheme -Value $new -Type DWord
Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Value $new -Type DWord
