# @menyou.title Show my IP addresses
# @menyou.description Lists this PC's network addresses and its public one
# @menyou.mode terminal
# @menyou.keywords ip address network public local

Get-NetIPAddress -AddressFamily IPv4 |
    Where-Object { $_.IPAddress -ne '127.0.0.1' } |
    Format-Table InterfaceAlias, IPAddress -AutoSize
try {
    $public = Invoke-RestMethod -Uri 'https://api.ipify.org' -TimeoutSec 5
    "Public address: $public"
} catch {
    'Public address: could not reach api.ipify.org'
}
