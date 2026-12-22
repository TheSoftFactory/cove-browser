'use strict';
const workspacePort = chrome.runtime.connect({name:'workspace'});
function sendWorkspace(message) {
  if(['showHistory','clearSiteData','nativeAddon'].includes(message.op)){
    const targets={showHistory:'chrome://history/',clearSiteData:'chrome://settings/clearBrowserData',nativeAddon:'chrome://extensions/'};
    chrome.tabs.create({url:targets[message.op]});
    return;
  }
  if(message.op==='saveBoost' && message.text.trim()) {
    const url=new URL(tab.url);
    if(!['http:','https:'].includes(url.protocol)) return;
    chrome.permissions.request({origins:[url.protocol+'//'+url.hostname+'/*']}).then(ok=>{
      if (ok) workspacePort.postMessage(message);
      else toast('Site permission is needed to apply a Boost');
    }).catch(()=>toast('Site access unavailable'));
  } else workspacePort.postMessage(message);
}
workspacePort.onMessage.addListener(({event,value})=>{
  if (['update','toast','preview','updateStatus','toolRefresh','syncStatus','showKey','routeResult'].includes(event))
    window[event](value);
  if(event==='page') {
    if(value==='command') palette('new');
    else if(value==='archive') action('archive');
    else if(value==='tools') openTools('traffic');
  }
});
workspacePort.onDisconnect.addListener(()=>{void chrome.runtime.lastError; toast('Workspace disconnected. Reload this tab to reconnect.')});
