# Insertion test target: a focused multiline text box. After -Seconds it
# writes the box's text and the current clipboard text (UTF-8) and exits.
param([Parameter(Mandatory)][string]$Out, [int]$Seconds = 6)
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form
$form.Text = "Echo insertion test"
$form.TopMost = $true
$form.Width = 420; $form.Height = 220
$box = New-Object System.Windows.Forms.TextBox
$box.Multiline = $true; $box.AcceptsReturn = $true; $box.Dock = "Fill"
$form.Controls.Add($box)
$form.Add_Shown({ $form.Activate(); $box.Focus() })
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = $Seconds * 1000
$timer.Add_Tick({
  $timer.Stop()
  $clip = [System.Windows.Forms.Clipboard]::GetText()
  [IO.File]::WriteAllText($Out, $box.Text + "`0" + $clip, [Text.Encoding]::UTF8)
  $form.Close()
})
$timer.Start()
[System.Windows.Forms.Application]::Run($form)
