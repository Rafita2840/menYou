# @menyou.title Copy the date and time
# @menyou.description Puts the current time, ISO 8601 style, on the clipboard
# @menyou.keywords now today timestamp iso date time

Set-Clipboard -Value (Get-Date -Format 'yyyy-MM-ddTHH:mm:sszzz')
