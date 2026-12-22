# @menyou.title Turn off the screen
# @menyou.description Turns off the monitors; move the mouse to wake them
# @menyou.keywords monitor display off sleep screen

Add-Type -Namespace MenYou -Name Screen -MemberDefinition @'
[DllImport("user32.dll")]
public static extern int PostMessage(int hWnd, int msg, int wParam, int lParam);
'@
# HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER, off.
[MenYou.Screen]::PostMessage(0xFFFF, 0x0112, 0xF170, 2) | Out-Null
