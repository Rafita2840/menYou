# @menyou.title Show free disk space
# @menyou.description Lists every drive with its free and total space
# @menyou.mode terminal
# @menyou.keywords drive storage free space ssd

Get-PSDrive -PSProvider FileSystem |
    Where-Object { $_.Used -ne $null } |
    Select-Object Name,
        @{ Name = 'Free (GB)'; Expression = { [math]::Round($_.Free / 1GB, 1) } },
        @{ Name = 'Total (GB)'; Expression = { [math]::Round(($_.Used + $_.Free) / 1GB, 1) } } |
    Format-Table -AutoSize
