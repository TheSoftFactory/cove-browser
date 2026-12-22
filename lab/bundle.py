"""Bundle the desktop workspace as extension-local resources with no inline scripts."""

import sys
from pathlib import Path

ui = Path("../ui")
out = Path(sys.argv[1])
html = (
    (ui / "index.html")
    .read_text()
    .replace("<title>Cove</title>", "<title>Cove Workspace</title>")
)
html = html.replace("script-src 'nonce-@NONCE@'", "script-src 'self'").replace(
    "style-src 'unsafe-inline'", "style-src 'self' 'unsafe-inline'"
)
html = html.replace(
    "<style>/*CSS*/</style>", '<link rel="stylesheet" href="workspace.css">'
)
html = (
    html[: html.index("<script nonce=")]
    + '<script src="connect.js"></script><script src="workspace.js"></script></body></html>'
)
(out / "workspace.html").write_text(html)
(out / "workspace.css").write_text(
    (ui / "style.css").read_text()
    + "\n"
    + (ui / "tools.css").read_text()
    + "\n.mac #nav {padding-left: 6px} #home[hidden] {display:none}\n"
)
app = (ui / "app.js").read_text()
app = app.replace(
    "window.ipc.postMessage('@CONTROL@' + JSON.stringify({ op, ...p }))",
    "sendWorkspace({op,...p})",
)
app = app.replace("$('home').hidden = !!tab && !modal;", "$('home').hidden = false;")
app = app.replace("Search engine<select", "Workspace search engine<select")
app = app.replace("Archive inactive Today tabs", "Archive inactive workspace tabs")
tools = (ui / "tools.js").read_text()
tools = tools.replace("every 15 seconds", "about every 30 seconds")
tools = tools.replace(
    "activity: () => '<p>Reading local activity…</p>',",
    """activity: () => toolRow('Chromium browsing history', 'Regular visits are stored locally. Manage or clear this profile in Chromium.', ctl('showHistory', 'History')) +
        toolRow('Site data', 'Review cookies, saved data and cached files.',ctl('clearSiteData', 'Manage data')),""",
)
tools = tools.replace("if (section === 'activity') send('showHistory');", "")
a = tools.index("function extensionPanel()")
b = tools.index("\n}", a) + 2
tools = (
    tools[:a]
    + """function extensionPanel() {
    return toolRow('Chromium extensions', 'Manage installed extensions, site access and toolbar actions.', ctl('nativeAddon', 'Manage'));
}"""
    + tools[b:]
)
(out / "workspace.js").write_text(
    (ui / "scene.js").read_text() + "\n" + app + "\n" + tools
)
