# @menyou.title Copy a new GUID
# @menyou.description Puts a new random GUID on the clipboard
# @menyou.keywords uuid id random developer

Set-Clipboard -Value ([guid]::NewGuid().ToString())
