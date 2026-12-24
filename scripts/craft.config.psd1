# craft.config.psd1 - per-repo settings for start.ps1 and scripts\release.ps1.
# Floor = $true: start.ps1 runs scripts\craft-floor.ps1 and stays closed when it fails.
@{
    Name        = 'sdrcraft'
    Display     = 'SDRCraft'
    AppPackage  = 'sdrcraft-app'
    AppBin      = 'sdrcraft'
    AppSmoke    = @('--smoke')
    CliPackage  = 'sdrcraft-mcp'
    CliBin      = 'sdrcraft-mcp'
    CliSmoke    = @('status')
    McpPackage  = 'sdrcraft-mcp'
    McpBin      = 'sdrcraft-mcp'
    McpArgs     = @('mcp-stdio')
    McpSmoke    = @()
    # The app starts this helper from its own folder (Use RSP1B).
    ExtraBins   = @('sdrcraft-app:sdrcraft-rsp')
    Installer   = $true
    Mcpb        = $false
    Floor       = $true
}
