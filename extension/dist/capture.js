import"./chunks/modulepreload-polyfill.js";import{a as e,c as t,d as n,f as r,g as i,h as a,i as o,l as s,m as c,n as l,o as u,p as d,r as f,s as p,t as m,u as h}from"./chunks/bridgeClient.js";var g=1024,_=1048576,v=0x40000000;function y(e){return e.replace(/&/g,`&amp;`).replace(/</g,`&lt;`).replace(/>/g,`&gt;`).replace(/"/g,`&quot;`)}function b(e){return!e||e<=0?`—`:e>=v?`${(e/v).toFixed(2)} GB`:e>=_?`${(e/_).toFixed(1)} MB`:e>=g?`${(e/g).toFixed(1)} KB`:`${e} B`}function x(e){if(e==null||!Number.isFinite(e)||e<0)return`—`;let t=Math.floor(e/60),n=Math.floor(e%60);return`${t}:${String(n).padStart(2,`0`)}`}function S(e){let t={id:`root`,name:`Archive Root`,fullPath:``,isDir:!0,expanded:!0,bytes:0,checked:!1,children:[]},n=1;for(let r of e){let e=r.name.replace(/\\/g,`/`).replace(/^\/+/,``);if(!e||e.endsWith(`/`))continue;let i=e.split(`/`).filter(Boolean),a=t;for(let t=0;t<i.length;t+=1){let o=i[t];if(t===i.length-1)a.children.push({id:`f-${n++}`,name:o,fullPath:e,isDir:!1,expanded:!1,bytes:r.uncompressed_size,checked:!0,children:[]});else{let e=a.children.find(e=>e.isDir&&e.name===`${o}/`);e||(e={id:`d-${n++}`,name:`${o}/`,fullPath:i.slice(0,t+1).join(`/`),isDir:!0,expanded:!0,bytes:0,checked:!1,children:[]},a.children.push(e)),a=e}}}let r=e=>{e.children.sort((e,t)=>e.isDir===t.isDir?e.name.localeCompare(t.name):e.isDir?-1:1);for(let t of e.children)t.isDir&&r(t)};return r(t),t}function C(e,t=[]){if(!e.isDir)return t.push(e),t;for(let n of e.children)C(n,t);return t}function w(e){if(!e.isDir)return e.checked?`checked`:`unchecked`;let t=C(e);if(t.length===0)return`unchecked`;let n=t.filter(e=>e.checked).length;return n===0?`unchecked`:n===t.length?`checked`:`indeterminate`}function T(e,t){if(e.id===t)return e;for(let n of e.children){let e=T(n,t);if(e)return e}return null}function E(e,t){if(!e.isDir)e.checked=t;else for(let n of e.children)E(n,t)}function D(e,t){if(e.isDir){e.id!==`root`&&(e.expanded=t);for(let n of e.children)D(n,t)}}function O(e,t){return!t||e.name.toLowerCase().includes(t)?!0:e.isDir&&e.children.some(e=>O(e,t))}var k={check:`<svg width="10" height="10" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 6.3L4.9 9L9.8 3"/></svg>`,dash:`<svg width="10" height="10" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M2.5 6H9.5"/></svg>`,checkLg:`<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3.2 8.4L6.4 11.6L12.8 4.8"/></svg>`,chevRight:`<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4l4 4-4 4"/></svg>`,chevDown:`<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>`,folder:`<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"><path d="M2 4.2a1 1 0 0 1 1-1h3l1.3 1.5H13a1 1 0 0 1 1 1v6.1a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.2z"/></svg>`,file:`<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"><path d="M3.5 2.2h5.8l3.2 3.2v8.4h-9V2.2z"/><path d="M9.3 2.2v3.2h3.2"/></svg>`,copy:`<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round"><rect x="5" y="5" width="8" height="8" rx="1.2"/><path d="M3 10.5V3.5A1.5 1.5 0 0 1 4.5 2h7"/></svg>`,sidebar:`<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M9.5 3v10"/></svg>`,pause:`<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M5.5 3.5v9M10.5 3.5v9"/></svg>`,play:`<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M5 3.5l7.5 4.5L5 12.5V3.5z"/></svg>`},A={cfg:null,appSettings:null,captureId:``,taskId:``,viewState:`capture`,theme:`light`,collapsed:!1,inspectorTab:`headers`,progressTab:`threads`,url:``,filename:`download.bin`,initialSuggestedFilename:``,filenameCustomized:!1,originPageUrl:``,headers:{},folder:``,folderCustomized:!1,category:`Default Folder`,threadsCount:16,optPrealloc:!0,optVerifySha:!0,expectedHash:``,tlsProfile:`chrome`,probing:!0,probeError:``,probe:null,rawHeadersOpen:!1,recentOpen:!1,splitMenuOpen:!1,copyFlash:!1,shaCopyFlash:!1,isZip:!1,zipLoading:!1,zipLatencyMs:0,zipError:``,zipSearch:``,zipTree:null,mirrors:[],newMirrorUrl:``,task:null,sparklineMBs:[],speedCapMBs:0,refreshInput:``,refreshBusy:!1,extractedFiles:[]},j=null,M=null,N=!1,P=!1;function F(e,t=`#2563EB`){let n=document.getElementById(`toast-root`);if(!n)return;let r=document.createElement(`div`);r.className=`toast-item`,r.style.borderLeftColor=t,r.textContent=e,n.appendChild(r),setTimeout(()=>{r.style.opacity=`0`,r.style.transition=`opacity 180ms ease`,setTimeout(()=>r.remove(),200)},2400)}function I(e,t,n){navigator.clipboard?.writeText(e).catch(()=>{}),t&&(A[t]=!0,$(),setTimeout(()=>{A[t]=!1,$()},1100)),F(n,`#15803D`)}function ee(){A.collapsed=!A.collapsed,$();let e=A.collapsed?426:924;chrome.windows.getCurrent(t=>{t?.id!==void 0&&chrome.windows.update(t.id,{width:e})})}function L(){let e=A.appSettings;return e?{"Default Folder":e.default_save_dir,Pictures:e.categories.pictures,Compressed:e.categories.compressed,Documents:e.categories.documents,Video:e.categories.video,Music:e.categories.audio,Programs:e.categories.programs}:{"Default Folder":A.folder}}function R(e){let t=e.trim().toLowerCase(),n=t.includes(`.`)?t.split(`.`).pop()??``:``;return[`zip`,`rar`,`7z`,`tar`,`gz`,`xz`,`zst`,`bz2`,`tgz`,`tbz2`].includes(n)?`Compressed`:[`exe`,`msi`,`msix`,`appx`,`iso`,`img`,`dmg`,`pkg`,`deb`,`rpm`,`apk`,`appimage`].includes(n)?`Programs`:[`mp4`,`mkv`,`webm`,`avi`,`mov`,`flv`,`wmv`,`m4v`,`mpeg`,`mpg`,`ts`].includes(n)?`Video`:[`mp3`,`flac`,`wav`,`aac`,`ogg`,`opus`,`m4a`,`wma`].includes(n)?`Music`:[`jpg`,`jpeg`,`png`,`gif`,`webp`,`bmp`,`svg`,`ico`,`avif`,`heic`,`tif`,`tiff`].includes(n)?`Pictures`:[`pdf`,`doc`,`docx`,`xls`,`xlsx`,`ppt`,`pptx`,`txt`,`csv`,`epub`,`md`,`rtf`].includes(n)?`Documents`:`Default Folder`}function z(){if(!A.appSettings||A.folderCustomized)return;let e=L();if(A.appSettings.auto_categorize){let t=R(A.filename);A.category=t,A.folder=e[t]||A.appSettings.default_save_dir}else A.category=`Default Folder`,A.folder=A.appSettings.default_save_dir}function B(t){if(!A.cfg||!t)return;if(j)try{j.close()}catch{}let n=new WebSocket(`ws://127.0.0.1:${A.cfg.port}/ws?token=${encodeURIComponent(A.cfg.token)}`);j=n,n.onmessage=e=>{try{let n=JSON.parse(String(e.data));n.type===`task_snapshot`&&n.task?.id===t&&V(n.task)}catch{}},M!==null&&clearInterval(M),M=window.setInterval(async()=>{if(A.cfg&&A.taskId)try{let t=(await e(A.cfg)).find(e=>e.id===A.taskId);t&&V(t)}catch{}},500)}function V(e){N&&A.task&&e.status!==`completed`&&(e.status=A.task.status,W(e.status)&&(e.speed_bps=0,e.connections_active=0)),A.task=e,A.filename=e.filename,A.url=e.url,e.status===`downloading`&&(A.sparklineMBs.push(Number((e.speed_bps/_).toFixed(2))),A.sparklineMBs.length>26&&A.sparklineMBs.shift()),e.status===`completed`?(A.viewState=`complete`,M!==null&&(clearInterval(M),M=null),$()):(A.viewState=`progress`,document.getElementById(`prog-speed-val`)?Q():$())}async function te(){if(A.cfg&&A.url){A.probing=!0,A.probeError=``,$();try{let e=A.filenameCustomized?A.filename.trim()||void 0:A.initialSuggestedFilename||void 0,t=await s(A.cfg,{url:A.url,filename:e,headers:A.headers,tls_profile:A.tlsProfile});if(A.probe=t,A.filenameCustomized||(A.filename=t.filename,z()),A.url=t.final_url,A.probing=!1,A.isZip=(t.filename.toLowerCase().endsWith(`.zip`)||(t.content_type??``).toLowerCase().includes(`zip`))&&t.accept_ranges,A.isZip){A.inspectorTab=`zip`,A.zipLoading=!0,$();try{let e=await o(A.cfg,{url:t.final_url,headers:A.headers,tls_profile:A.tlsProfile});A.zipLatencyMs=e.elapsed_ms,A.zipTree=S(e.entries),A.zipLoading=!1}catch(e){A.zipError=String(e),A.zipLoading=!1}}}catch(e){A.probing=!1,A.probeError=e instanceof Error?e.message:String(e)}$()}}async function ne(e){if(A.cfg)try{let t=(A.filenameCustomized||A.probe?.filename||A.initialSuggestedFilename)&&A.filename.trim()||void 0,n=await m(A.cfg,{url:A.url.trim(),origin_page_url:A.originPageUrl||void 0,filename:t,save_dir:A.folder.trim()||void 0,custom_folder:A.folderCustomized,connections:A.threadsCount,headers:A.headers,start_immediately:e,expected_sha256:A.expectedHash.trim()||void 0,tls_profile:A.tlsProfile});A.captureId&&await new Promise(e=>{chrome.runtime.sendMessage({type:`pd_commit_chrome_handoff`,captureId:A.captureId,taskId:n.id},()=>e())}),A.taskId=n.id,A.task=n,A.refreshInput=n.url,A.viewState=`progress`,B(n.id),e||F(`Added to PD Manager Queue`,`#2563EB`),$()}catch(e){F(`Failed to start: ${String(e)}`,`#B91C1C`)}}async function re(){if(!A.cfg||!A.zipTree)return;let e=C(A.zipTree).filter(e=>e.checked).map(e=>e.fullPath);if(e.length===0)F(`Select at least one file in the Remote ZIP tree`,`#B45309`);else try{A.captureId&&await new Promise(e=>{chrome.runtime.sendMessage({type:`pd_commit_chrome_handoff`,captureId:A.captureId},()=>e())});let t=await l(A.cfg,{url:A.url,save_dir:A.folder.trim()||void 0,entries:e,headers:A.headers,tls_profile:A.tlsProfile});A.extractedFiles=t.extracted,A.viewState=`complete`,F(`Extracted ${t.extracted.length} file(s) from remote ZIP`,`#15803D`),$()}catch(e){F(`Remote ZIP extract failed: ${String(e)}`,`#B91C1C`)}}function ie(){let e=Object.keys(L()),t=A.appSettings?.recent_folders??[],n=A.probe?.total_bytes?b(A.probe.total_bytes):`Size unknown`,r=A.probeError?`<span class="pill-red">Probe warning</span>`:A.probing?`<span class="pill-neutral">Probing headers...</span>`:A.probe?.accept_ranges?`<span class="pill-green">Resume Supported</span>`:`<span class="pill-amber">Single Stream</span>`,i=Object.keys(A.headers).length;return`
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div class="section-label">Download Source &amp; Target</div>

        <div class="inset-card">
          <div class="file-title" title="${y(A.filename)}">${y(A.filename)}</div>
          <div class="badge-row">
            <span class="mono" style="font-size: 11px; color: var(--text-muted);">${n} · BoringSSL ${A.tlsProfile}</span>
            ${r}
          </div>
          ${A.probeError?`<div class="banner-err" style="margin-top: 7px;">${y(A.probeError)}</div>`:``}
        </div>

        <div class="form-grid">
          <div class="form-row">
            <label class="form-label" for="inp-url">URL</label>
            <div class="input-wrap">
              <input id="inp-url" class="field-input mono" type="text" value="${y(A.url)}" />
              <button id="btn-copy-url" class="btn btn-sm" title="Copy URL">${A.copyFlash?k.check:k.copy}</button>
            </div>
          </div>

          <div class="form-row">
            <label class="form-label" for="inp-filename">File Name</label>
            <input id="inp-filename" class="field-input mono" type="text" value="${y(A.filename)}" />
          </div>

          <div class="form-row">
            <label class="form-label" for="inp-folder">Save To</label>
            <div class="input-wrap">
              <input id="inp-folder" class="field-input mono" type="text" value="${y(A.folder)}" />
              ${t.length>0?`<button id="btn-recent-dd" class="btn btn-sm" title="Recent Folders">${k.chevDown}</button>`:``}
              <button id="btn-browse-folder" class="btn btn-sm" title="Choose a custom folder in File Explorer">${k.folder} Folder</button>
              ${A.recentOpen?`<div class="dropdown-menu">
                      ${t.map(e=>`<button class="dropdown-item mono" data-recent-path="${y(e)}">${k.folder} ${y(e)}</button>`).join(``)}
                    </div>`:``}
            </div>
          </div>

          <div class="form-row">
            <label class="form-label" for="sel-category">Category</label>
            <select id="sel-category" class="field-input">
              ${e.map(e=>`<option ${A.category===e?`selected`:``}>${y(e)}</option>`).join(``)}
              ${A.folderCustomized?`<option value="Custom Folder" ${A.category===`Custom Folder`?`selected`:``}>Custom Folder (this download)</option>`:``}
            </select>
          </div>

          <div class="form-row">
            <label class="form-label" for="sel-threads">Threads</label>
            <select id="sel-threads" class="field-input">
              ${[[32,`32 threads · turbo`],[16,`16 threads · max speed`],[8,`8 threads · dynamic work-stealing`],[4,`4 threads · low overhead`],[1,`1 thread · single stream`]].map(([e,t])=>`<option value="${e}" ${A.threadsCount===e?`selected`:``}>${t}</option>`).join(``)}
            </select>
          </div>

          <div class="form-row">
            <span class="form-label">Session Auth</span>
            <span style="font-size: 11.5px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
              ${i>0?`${i} forwarded browser headers`:`None required (Public)`}
            </span>
          </div>
        </div>

        <div class="divider"></div>

        <div class="cb-row" data-opt="optPrealloc">
          <span class="pd-cb ${A.optPrealloc?`checked`:``}">${A.optPrealloc?k.check:``}</span>
          <span>NTFS Sparse .pdpart pre-allocation</span>
        </div>
        <div class="cb-row" data-opt="optVerifySha">
          <span class="pd-cb ${A.optVerifySha?`checked`:``}">${A.optVerifySha?k.check:``}</span>
          <span>Verify SHA-256 on completion</span>
        </div>

        <div class="mono" style="font-size: 10.5px; color: var(--text-muted);">
          Hold bypass key in browser to skip capture · <button id="btn-chrome-fallback" class="btn-sm" style="border:none;background:transparent;color:var(--speed-cobalt);cursor:pointer;padding:0;text-decoration:underline;">Use Chrome instead</button>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-cap-cancel" class="btn">Cancel</button>
        <div style="display: flex; gap: 6px;">
          <button id="btn-cap-queue" class="btn">Queue Later</button>
          <button id="btn-cap-start" class="btn btn-primary">Start Download</button>
        </div>
      </div>
    </div>
  `}function H(e,t,n){if(!O(e,n))return``;if(e.id===`root`)return e.children.map(e=>H(e,0,n)).join(``);let r=t*16,i=w(e),a=i===`checked`?k.check:i===`indeterminate`?k.dash:``;if(e.isDir){let o=n?!0:e.expanded,s=C(e).reduce((e,t)=>e+t.bytes,0);return`
      <div class="tree-row" style="padding-left: ${8+r}px;">
        <div style="display:flex;align-items:center;gap:6px;min-width:0;flex:1;">
          <button class="btn-icon" data-zip-exp="${e.id}">${o?k.chevDown:k.chevRight}</button>
          <span class="pd-cb ${i}" data-zip-cb="${e.id}">${a}</span>
          <span style="color:var(--text-muted);">${k.folder}</span>
          <span style="font-weight:500;overflow:hidden;text-overflow:ellipsis;">${y(e.name)}</span>
        </div>
        <span class="mono" style="font-size:11px;color:var(--text-muted);">${b(s)}</span>
      </div>
      ${o?e.children.map(e=>H(e,t+1,n)).join(``):``}
    `}return`
    <div class="tree-row" style="padding-left: ${28+r}px;">
      <div style="display:flex;align-items:center;gap:6px;min-width:0;flex:1;cursor:pointer;" data-zip-cb="${e.id}">
        <span class="pd-cb ${i}">${a}</span>
        <span style="color:var(--text-muted);">${k.file}</span>
        <span style="color:var(--text-secondary);overflow:hidden;text-overflow:ellipsis;">${y(e.name)}</span>
      </div>
      <span class="mono" style="font-size:11px;color:var(--text-muted);">${b(e.bytes)}</span>
    </div>
  `}function ae(){let e=A.zipTree?C(A.zipTree).filter(e=>e.checked):[],t=e.reduce((e,t)=>e+t.bytes,0),n=`
    <div class="tabs-bar">
      <button class="insp-tab ${A.inspectorTab===`zip`?`active`:``}" data-insp-tab="zip" ${A.isZip?``:`disabled`}>
        Remote ZIP ${A.isZip?`<span class="pill-neutral mono">${e.length}</span>`:`<span class="mono" style="font-size:9.5px;">N/A</span>`}
      </button>
      <button class="insp-tab ${A.inspectorTab===`headers`?`active`:``}" data-insp-tab="headers">Headers &amp; Auth</button>
      <button class="insp-tab ${A.inspectorTab===`integrity`?`active`:``}" data-insp-tab="integrity">Integrity</button>
      <button class="insp-tab ${A.inspectorTab===`mirrors`?`active`:``}" data-insp-tab="mirrors">Mirrors</button>
    </div>
  `,r=``,i=``;if(A.inspectorTab===`zip`&&A.isZip){let n=A.zipSearch.trim().toLowerCase();r=`
      <div style="padding:8px 12px;border-bottom:1px solid var(--hairline);display:flex;align-items:center;justify-content:space-between;gap:8px;">
        <div style="display:flex;align-items:center;gap:8px;">
          <span style="font-weight:600;font-size:12px;">Remote ZIP Inspector</span>
          <span class="pill-neutral mono">${A.zipLoading?`Fetching EOCD...`:`HTTP Range · ${A.zipLatencyMs} ms`}</span>
        </div>
        <input id="zip-search" class="field-input" style="height:24px;width:168px;" type="text" placeholder="Filter contents..." value="${y(A.zipSearch)}" />
      </div>
      <div style="padding:5px 12px;border-bottom:1px solid var(--hairline);background:var(--chrome-mist);display:flex;gap:10px;font-size:11px;">
        <button id="zip-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-primary);padding:0;">All</button>
        <button id="zip-none" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-primary);padding:0;">None</button>
        <span style="color:var(--hairline-strong);">|</span>
        <button id="zip-exp-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-secondary);padding:0;">Expand all</button>
        <button id="zip-col-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-secondary);padding:0;">Collapse all</button>
      </div>
      <div style="flex:1;overflow-y:auto;padding:6px;">
        ${A.zipLoading?`<div style="padding:20px;text-align:center;color:var(--text-muted);">Inspecting Remote ZIP Central Directory over HTTP Range...</div>`:A.zipError?`<div class="banner-err">${y(A.zipError)}</div>`:A.zipTree?H(A.zipTree,0,n)||`<div style="padding:20px;text-align:center;color:var(--text-muted);">No matching entries</div>`:``}
      </div>
    `,i=`
      <div class="pd-right-footer">
        <span class="mono" style="font-size:11px;color:var(--text-secondary);">Selected: <strong>${e.length}</strong> · ${b(t)}</span>
        <button id="btn-dl-selected" class="btn" ${A.zipLoading||e.length===0?`disabled`:``}>Download Selected Only</button>
      </div>
    `}else if(A.inspectorTab===`headers`){let e=A.probe,t=[[`HTTP Status`,e?String(e.status_code):A.probing?`Probing...`:`—`],[`Content-Type`,e?.content_type??`application/octet-stream`],[`Accept-Ranges`,e?.accept_ranges?`bytes (Multi-connection ready)`:`Single-stream`],[`Content-Length`,e?.total_bytes?`${e.total_bytes.toLocaleString()} B (${b(e.total_bytes)})`:`Unknown`],[`ETag`,e?.etag??`None`],[`Referrer`,A.originPageUrl||`None`],[`Forwarded Headers`,String(Object.keys(A.headers).length)]],n=(e?.raw_headers??[]).map(([e,t])=>`${e}: ${t}`).join(`
`);r=`
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <div style="border:1px solid var(--hairline);border-radius:6px;overflow:hidden;">
          <table class="tel-table">
            <tbody>
              ${t.map(([e,t])=>`<tr><td style="width:34%;background:var(--chrome-mist);color:var(--text-muted);font-weight:500;">${e}</td><td class="mono">${y(t)}</td></tr>`).join(``)}
            </tbody>
          </table>
        </div>
        <div>
          <button id="btn-raw-hdr" class="btn btn-sm">${A.rawHeadersOpen?k.chevDown:k.chevRight} Raw Response Headers</button>
          ${A.rawHeadersOpen?`<pre class="mono inset-card" style="margin-top:8px;font-size:10.5px;overflow-x:auto;">${y(n||`No headers captured yet`)}</pre>`:``}
        </div>
      </div>
    `,i=`<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">Synced with PD Manager Bridge</span><span class="pill-green">HTML Guard Active</span></div>`}else if(A.inspectorTab===`integrity`)r=`
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <label class="form-label" for="inp-expected-hash">Expected SHA-256 Checksum (optional)</label>
        <input id="inp-expected-hash" class="field-input mono" type="text" placeholder="Paste 64-char hex SHA-256 or leave blank to compute automatically..." value="${y(A.expectedHash)}" />
        <div class="inset-card" style="margin-top:6px;">
          <div style="display:flex;justify-content:space-between;align-items:center;">
            <strong style="font-size:12px;">HTML Block-Page Guard</strong>
            <span class="pill-green">Active</span>
          </div>
          <p style="margin:6px 0 0;font-size:11px;color:var(--text-muted);">
            Aborts automatically if server responds with an HTML Cloudflare/login challenge page for a binary target.
          </p>
        </div>
      </div>
    `,i=`<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">SHA-256 verified before final commit</span></div>`;else{let e=``;try{e=new URL(A.url).hostname}catch{e=A.url}r=`
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <div class="inset-card">
          <div style="font-size:11px;color:var(--text-muted);margin-bottom:4px;">Primary Origin</div>
          <div class="mono" style="font-size:11.5px;font-weight:600;">${y(e)}</div>
        </div>
      </div>
    `,i=`<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">Direct multi-connection enabled</span></div>`}return`<div class="pd-right-pane">${n}${r}${i}</div>`}function U(){let e=A.sparklineMBs;if(e.length<2)return`<div class="inset-card mono" style="height:44px;display:flex;align-items:center;justify-content:center;font-size:11px;color:var(--text-muted);">Measuring live throughput...</div>`;let t=Math.max(2,...e)*1.15,n=360/(e.length-1),r=e.map((e,r)=>`${(r*n).toFixed(1)},${(44-e/t*38-3).toFixed(1)}`).join(` `);return`
    <svg width="100%" height="44" viewBox="0 0 360 44" preserveAspectRatio="none" style="display:block;border:1px solid var(--hairline);border-radius:6px;background:var(--pure-canvas);">
      <polygon points="0,44 ${r} 360,44" fill="rgba(37, 99, 235, 0.08)" />
      <polyline fill="none" stroke="#2563EB" stroke-width="1.6" points="${r}" />
    </svg>
  `}function W(e){return e===`paused`||e===`queued`||e===`expired`||e===`blocked_html`||e===`error`}function G(e){return e===`expired`||e===`blocked_html`||e===`error`}function K(e,t){return e.segments.length>0?e.segments.map(e=>{let t=Math.max(1,e.end_byte-e.start_byte),n=Math.min(100,e.downloaded_bytes/t*100);return`<div class="seg-cell"><div class="seg-cell-fill ${e.state===`stealing`?`stealing`:``}" style="width:${n.toFixed(1)}%;"></div></div>`}).join(``):`<div class="seg-cell" style="grid-column:1 / -1;"><div class="seg-cell-fill" style="width:${t.toFixed(1)}%;"></div></div>`}function q(e){return G(e.status)?`<div class="banner-warn">
    <div class="banner-msg"><strong>${y(e.status)}</strong> · ${y(e.error_message||`Session expired — progress saved safely in .pdpart`)}</div>
    <div style="display:flex;gap:4px;min-width:0;width:100%;">
      <input id="inp-refresh-url" class="field-input mono" style="height:24px;flex:1;min-width:0;" value="${y(A.refreshInput||e.url)}" />
      <button id="btn-refresh-link" class="btn btn-sm" style="flex-shrink:0;" ${A.refreshBusy?`disabled`:``}>${A.refreshBusy?`Refreshing...`:`Refresh Link`}</button>
    </div>
  </div>`:``}function J(e){return G(e.status)?`retry`:e.status===`paused`||e.status===`queued`?`resume`:`pause`}function Y(e){let t=J(e);return t===`retry`?`${k.play} Retry`:t===`resume`?`${k.play} Resume`:`${k.pause} Pause`}function oe(){let e=[0,100,50,25,10,5,2,1];return(e.includes(A.speedCapMBs)?e:[0,A.speedCapMBs,100,50,25,10,5,2,1].filter((e,t,n)=>n.indexOf(e)===t)).map(e=>{let t=e===0?`Uncapped`:`${e} MB/s`;return`<option value="${e}" ${A.speedCapMBs===e?`selected`:``}>${t}</option>`}).join(``)}function X(e){let t=e?.segments??[],n=e?G(e.status):!1;return A.progressTab===`threads`?t.length>0?`<div id="prog-scroll-box" style="flex:1;overflow-y:auto;">
        <table class="tel-table">
          <thead><tr><th style="width:14%;">Thread</th><th style="width:32%;">Byte Range</th><th style="width:24%;">Progress</th><th style="width:15%;">Speed</th><th style="width:15%;">State</th></tr></thead>
          <tbody>
            ${t.map(e=>{let t=Math.max(1,e.end_byte-e.start_byte),n=Math.min(100,e.downloaded_bytes/t*100);return`<tr>
                  <td class="mono">T-${String(e.id).padStart(2,`0`)}</td>
                  <td class="mono" style="color:var(--text-secondary);">${b(e.start_byte)}–${b(e.end_byte)}</td>
                  <td><div style="display:flex;align-items:center;gap:6px;"><div style="flex:1;height:5px;background:var(--track-bg);border-radius:2px;overflow:hidden;"><div style="width:${n.toFixed(0)}%;height:100%;background:${e.state===`stealing`?`var(--electric-sky)`:`var(--speed-cobalt)`};"></div></div><span class="mono" style="font-size:10px;width:28px;text-align:right;">${n.toFixed(0)}%</span></div></td>
                  <td class="mono">${e.state===`done`?`—`:`${(e.speed_bps/_).toFixed(1)} MB/s`}</td>
                  <td class="mono">${e.state}</td>
                </tr>`}).join(``)}
          </tbody>
        </table>
      </div>`:`<div id="prog-scroll-box" class="pane-scroll" style="background:var(--pure-canvas);justify-content:center;">
      <div class="${n?`banner-err`:`inset-card`}" style="max-width:440px;margin:0 auto;width:100%;">
        <div style="font-weight:600;margin-bottom:4px;">
          ${n?`Transfer ${y(e?.status??`error`)}`:e?.status===`probing`?`Probing Remote Server...`:e?.status===`paused`?`Download Paused`:`Waiting for Segment Workers`}
        </div>
        <div class="banner-msg" style="color:var(--text-secondary);">
          ${n?y(e?.error_message||`No active transfer threads. Click Retry or update the download link on the left.`):e?.status===`paused`?`Progress is safely saved in .pdpart. Click Resume anytime to continue.`:`Opening HTTPS/HTTP2 connections and allocating sparse .pdpart ranges...`}
        </div>
      </div>
    </div>`:`<div id="prog-scroll-box" style="flex:1;overflow-y:auto;">
    <table class="tel-table">
      <thead><tr><th>Destination File</th><th style="width:22%;">Size</th><th style="width:22%;">Status</th></tr></thead>
      <tbody>
        <tr>
          <td class="mono" title="${y(e?.final_path??A.folder)}">${y(e?.final_path??A.folder)}</td>
          <td class="mono">${b(e?.total_bytes??0)}</td>
          <td class="mono">${y(e?.status??`active`)}</td>
        </tr>
      </tbody>
    </table>
  </div>`}function se(){let e=A.task;if(!e)return`<div class="pd-left-pane"><div class="pane-scroll">Connecting...</div></div>`;let t=e.total_bytes>0?Math.min(100,e.downloaded_bytes/e.total_bytes*100):0,n=e.speed_bps/_,r=G(e.status),i=W(e.status),a=Math.max(1,e.segments.length||8);return`
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div>
          <div id="prog-file-title" class="file-title" title="${y(e.filename)}">${y(e.filename)}</div>
          <div id="prog-status-line" class="mono" style="font-size:11px;color:var(--text-muted);margin-top:2px;">
            ${b(e.downloaded_bytes)} / ${b(e.total_bytes)} · ${y(e.status)}
          </div>
        </div>

        <div class="inset-card">
          <div class="speed-readout">
            <span id="prog-speed-val" class="mono speed-big">${i?`0.0 MB/s`:`${n.toFixed(1)} MB/s`}</span>
            <div class="mono" style="display:flex;gap:8px;font-size:12px;">
              <span id="prog-pct-val" style="font-weight:600;color:var(--speed-cobalt);">${t.toFixed(1)}%</span>
              <span id="prog-eta-val" style="color:var(--text-muted);">ETA ${x(e.eta_secs)}</span>
            </div>
          </div>
          <div id="prog-seg-track" class="seg-track" style="margin-top:8px;grid-template-columns:repeat(${Math.min(32,a)},minmax(0,1fr));">
            ${K(e,t)}
          </div>
        </div>

        <div id="prog-sparkline-slot">${U()}</div>

        <div id="prog-expired-slot" data-expired="${r?`1`:`0`}">${q(e)}</div>

        <div class="stat-grid">
          <div class="stat-pair"><span style="color:var(--text-muted);">Channels</span><span id="prog-channels-val" class="mono">${e.connections_active} / ${e.connections_max}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Elapsed</span><span id="prog-elapsed-val" class="mono">${x(e.elapsed_secs)}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Storage</span><span class="mono">Sparse .pdpart</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Background</span><span class="mono" style="color:var(--status-green-text);">Safe if closed</span></div>
        </div>

        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;padding-top:4px;">
          <span style="font-size:11px;color:var(--text-muted);">Global Speed Cap:</span>
          <select id="sel-speed-cap" class="field-input mono" style="height:24px;width:110px;">
            ${oe()}
          </select>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-prog-cancel" class="btn">Cancel &amp; Delete</button>
        <div style="display:flex;gap:6px;">
          <button id="btn-prog-pause" class="btn" data-pause-mode="${J(e)}" ${N?`disabled`:``}>${Y(e)}</button>
          <button id="btn-open-queue" class="btn btn-primary">Open Main Queue</button>
        </div>
      </div>
    </div>
  `}function ce(){let e=A.task,t=e?.segments??[],n=`
    <div class="tabs-bar">
      <button id="prog-threads-tab" class="insp-tab ${A.progressTab===`threads`?`active`:``}" data-prog-tab="threads">Threads (${t.length})</button>
      <button id="prog-files-tab" class="insp-tab ${A.progressTab===`files`?`active`:``}" data-prog-tab="files">File Target</button>
    </div>
  `,r=`
    <div class="pd-right-footer">
      <span id="prog-written-val" class="mono" style="font-size:11px;color:var(--text-secondary);">Written: <strong>${b(e?.downloaded_bytes??0)}</strong> / ${b(e?.total_bytes??0)}</span>
      <span class="mono" style="font-size:11px;color:var(--text-muted);">Synced live with PD Manager Desktop</span>
    </div>
  `;return`<div class="pd-right-pane">${n}<div id="prog-right-content" style="flex:1;display:flex;flex-direction:column;min-height:0;">${X(e)}</div>${r}</div>`}function Z(){let e=e=>document.getElementById(e),t=e(`inp-refresh-url`);t?.addEventListener(`input`,()=>{A.refreshInput=t.value}),e(`btn-refresh-link`)?.addEventListener(`click`,async()=>{if(!A.cfg||!A.task)return;let t=(A.refreshInput||A.task.url).trim();if(!t)return;A.refreshBusy=!0;let n=e(`btn-refresh-link`);n&&(n.disabled=!0,n.textContent=`Refreshing...`);try{await h(A.cfg,A.task.id,t,A.headers),F(`URL refreshed — resuming download cleanly`,`#15803D`)}catch(e){F(`Refresh failed: ${String(e)}`,`#B91C1C`)}finally{A.refreshBusy=!1;let t=e(`btn-refresh-link`);t&&(t.disabled=!1,t.textContent=`Refresh Link`)}})}function Q(){let e=A.task;if(!e)return;let t=e=>document.getElementById(e),n=e.total_bytes>0?Math.min(100,e.downloaded_bytes/e.total_bytes*100):0,r=e.speed_bps/_,i=G(e.status),a=W(e.status),o=Math.max(1,e.segments.length||8),s=t(`prog-file-title`);s&&s.textContent!==e.filename&&(s.textContent=e.filename,s.setAttribute(`title`,e.filename));let c=t(`prog-status-line`);c&&(c.textContent=`${b(e.downloaded_bytes)} / ${b(e.total_bytes)} · ${e.status}`);let l=t(`prog-speed-val`);l&&(l.textContent=a?`0.0 MB/s`:`${r.toFixed(1)} MB/s`);let u=t(`prog-pct-val`);u&&(u.textContent=`${n.toFixed(1)}%`);let d=t(`prog-eta-val`);d&&(d.textContent=`ETA ${x(e.eta_secs)}`);let f=t(`prog-seg-track`);f&&(f.style.gridTemplateColumns=`repeat(${Math.min(32,o)},minmax(0,1fr))`,f.innerHTML=K(e,n));let p=t(`prog-sparkline-slot`);p&&(p.innerHTML=U());let m=t(`prog-expired-slot`);m&&m.dataset.expired===`1`!==i&&(m.dataset.expired=i?`1`:`0`,m.innerHTML=q(e),i&&Z());let h=t(`prog-channels-val`);h&&(h.textContent=`${e.connections_active} / ${e.connections_max}`);let g=t(`prog-elapsed-val`);g&&(g.textContent=x(e.elapsed_secs));let v=t(`btn-prog-pause`);if(v){v.disabled=N;let t=J(e);v.dataset.pauseMode!==t&&(v.dataset.pauseMode=t,v.innerHTML=Y(e))}let y=t(`sel-speed-cap`);if(y&&!P&&document.activeElement!==y){let e=String(A.speedCapMBs);y.value!==e&&Array.from(y.options).some(t=>t.value===e)&&(y.value=e)}let S=t(`prog-threads-tab`);S&&(S.textContent=`Threads (${e.segments.length})`);let C=t(`prog-right-content`);if(C){let n=t(`prog-scroll-box`)?.scrollTop??0;C.innerHTML=X(e);let r=t(`prog-scroll-box`);r&&n>0&&(r.scrollTop=n)}let w=t(`prog-written-val`);w&&(w.innerHTML=`Written: <strong>${b(e.downloaded_bytes)}</strong> / ${b(e.total_bytes)}`)}function le(){let e=A.task,t=e&&e.elapsed_secs>0?(e.total_bytes/_/e.elapsed_secs).toFixed(1):`Fast`,n=e?.sha256??`Verified`;return`
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div style="display:flex;align-items:center;gap:10px;">
          <div style="width:32px;height:32px;border-radius:999px;background:var(--status-green-bg);color:var(--status-green-text);border:1px solid var(--status-green-border);display:flex;align-items:center;justify-content:center;">
            ${k.checkLg}
          </div>
          <div>
            <div style="font-weight:600;font-size:13px;">Download Complete</div>
            <div class="mono" style="font-size:11px;color:var(--status-green-text);">Atomic commit (.pdpart finalized)</div>
          </div>
        </div>

        <div class="inset-card" style="display:flex;flex-direction:column;gap:5px;font-size:11.5px;">
          <div style="font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${y(e?.filename??A.filename)}</div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Total Written</span><span class="mono">${b(e?.total_bytes??A.extractedFiles.reduce((e,t)=>e+t.bytes,0))}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Elapsed</span><span class="mono">${x(e?.elapsed_secs??0)}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Avg Speed</span><span class="mono">${t}${t===`Fast`?``:` MB/s`}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Saved To</span><span class="mono" style="overflow:hidden;text-overflow:ellipsis;max-width:250px;">${y(e?.final_path??A.folder)}</span></div>
        </div>

        <div style="border:1px solid var(--hairline);background:var(--pure-canvas);border-radius:6px;padding:10px;">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:5px;">
            <span class="section-label">SHA-256 Checksum</span>
            <button id="btn-copy-sha" class="btn btn-sm">${A.shaCopyFlash?`Copied`:`${k.copy} Copy Hash`}</button>
          </div>
          <div class="mono" style="font-size:10px;word-break:break-all;color:var(--text-secondary);">${y(n)}</div>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-reveal-file" class="btn">Show in Explorer</button>
        <div style="display:flex;gap:6px;">
          <button id="btn-open-file" class="btn">Open File</button>
          <button id="btn-open-queue" class="btn btn-primary">Main Queue</button>
        </div>
      </div>
    </div>
  `}function ue(){let e=e=>document.getElementById(e);e(`title-collapse-btn`)?.addEventListener(`click`,ee),e(`btn-theme-toggle`)?.addEventListener(`click`,()=>{A.theme=A.theme===`light`?`dark`:`light`,$()});let i=e(`inp-url`);i?.addEventListener(`input`,()=>{A.url=i.value});let o=e(`inp-filename`);o?.addEventListener(`input`,()=>{A.filename=o.value,A.filenameCustomized=!0,z();let t=e(`sel-category`),n=e(`inp-folder`);A.folderCustomized||(t&&(t.value=A.category),n&&(n.value=A.folder))}),e(`btn-copy-url`)?.addEventListener(`click`,()=>I(A.url,`copyFlash`,`URL copied`)),e(`btn-recent-dd`)?.addEventListener(`click`,e=>{e.stopPropagation(),A.recentOpen=!A.recentOpen,$()}),e(`btn-browse-folder`)?.addEventListener(`click`,async()=>{if(A.cfg)try{let e=await t(A.cfg,A.folder,`Choose Destination Folder for This Download`);e&&(A.folder=e,A.folderCustomized=!0,A.category=`Custom Folder`,$())}catch(e){F(`Folder picker unavailable: ${String(e)}`,`#B45309`)}}),document.querySelectorAll(`[data-recent-path]`).forEach(e=>{e.addEventListener(`click`,()=>{A.folder=e.dataset.recentPath??A.folder,A.folderCustomized=!0,A.category=`Custom Folder`,A.recentOpen=!1,$()})});let s=e(`inp-folder`);s?.addEventListener(`input`,()=>{A.folder=s.value,A.folderCustomized=!0,A.category=`Custom Folder`});let l=e(`sel-category`);l?.addEventListener(`change`,()=>{A.category=l.value;let e=L();e[A.category]&&(A.folder=e[A.category],A.folderCustomized=A.category!==R(A.filename)),$()});let f=e(`sel-threads`);f?.addEventListener(`change`,()=>{A.threadsCount=Number(f.value)||8}),document.querySelectorAll(`[data-opt]`).forEach(e=>{e.addEventListener(`click`,()=>{let t=e.dataset.opt;t===`optPrealloc`&&(A.optPrealloc=!A.optPrealloc),t===`optVerifySha`&&(A.optVerifySha=!A.optVerifySha),$()})}),e(`btn-cap-cancel`)?.addEventListener(`click`,()=>{chrome.runtime.sendMessage({type:`pd_cancel_chrome_handoff`,captureId:A.captureId,useBrowserFallback:!1},()=>window.close())}),e(`btn-chrome-fallback`)?.addEventListener(`click`,()=>{chrome.runtime.sendMessage({type:`pd_cancel_chrome_handoff`,captureId:A.captureId,useBrowserFallback:!0},()=>window.close())}),e(`btn-cap-queue`)?.addEventListener(`click`,()=>void ne(!1)),e(`btn-cap-start`)?.addEventListener(`click`,()=>void ne(!0)),document.querySelectorAll(`[data-insp-tab]`).forEach(e=>{e.addEventListener(`click`,()=>{A.inspectorTab=e.dataset.inspTab??`headers`,$()})});let m=e(`zip-search`);m?.addEventListener(`input`,()=>{A.zipSearch=m.value;let t=m.selectionStart??m.value.length;$();let n=e(`zip-search`);n&&(n.focus(),n.setSelectionRange(t,t))}),e(`zip-all`)?.addEventListener(`click`,()=>{A.zipTree&&E(A.zipTree,!0),$()}),e(`zip-none`)?.addEventListener(`click`,()=>{A.zipTree&&E(A.zipTree,!1),$()}),e(`zip-exp-all`)?.addEventListener(`click`,()=>{A.zipTree&&D(A.zipTree,!0),$()}),e(`zip-col-all`)?.addEventListener(`click`,()=>{A.zipTree&&D(A.zipTree,!1),$()}),document.querySelectorAll(`[data-zip-exp]`).forEach(e=>{e.addEventListener(`click`,t=>{if(t.stopPropagation(),!A.zipTree)return;let n=T(A.zipTree,e.dataset.zipExp??``);n&&(n.expanded=!n.expanded,$())})}),document.querySelectorAll(`[data-zip-cb]`).forEach(e=>{e.addEventListener(`click`,()=>{if(!A.zipTree)return;let t=T(A.zipTree,e.dataset.zipCb??``);t&&(E(t,w(t)!==`checked`),$())})}),e(`btn-dl-selected`)?.addEventListener(`click`,()=>void re()),e(`btn-raw-hdr`)?.addEventListener(`click`,()=>{A.rawHeadersOpen=!A.rawHeadersOpen,$()});let h=e(`inp-expected-hash`);h?.addEventListener(`input`,()=>{A.expectedHash=h.value}),document.querySelectorAll(`[data-prog-tab]`).forEach(e=>{e.addEventListener(`click`,()=>{A.progressTab=e.dataset.progTab??`threads`,$()})});let g=e(`sel-speed-cap`);g?.addEventListener(`mousedown`,()=>{P=!0}),g?.addEventListener(`focus`,()=>{P=!0}),g?.addEventListener(`blur`,()=>{P=!1}),g?.addEventListener(`change`,()=>{P=!1,A.speedCapMBs=Number(g.value)||0,A.cfg&&(c(A.cfg,A.speedCapMBs>0?Math.round(A.speedCapMBs*_):null),F(A.speedCapMBs>0?`Speed limit: ${A.speedCapMBs} MB/s`:`Speed limit: Uncapped`))}),e(`btn-prog-pause`)?.addEventListener(`click`,async()=>{if(!A.cfg||!A.task||N)return;let e=A.task,t=W(e.status);N=!0,e.status=t?`probing`:`paused`,t||(e.speed_bps=0,e.connections_active=0),Q();try{t?await r(A.cfg,e.id):await p(A.cfg,e.id)}catch(e){F(`Action failed: ${String(e)}`,`#B91C1C`)}finally{N=!1,Q()}}),e(`btn-prog-cancel`)?.addEventListener(`click`,async()=>{A.cfg&&A.task&&(await n(A.cfg,A.task.id,!0),window.close())}),Z(),e(`btn-open-queue`)?.addEventListener(`click`,()=>{A.cfg&&a(A.cfg)}),e(`btn-copy-sha`)?.addEventListener(`click`,()=>I(A.task?.sha256??``,`shaCopyFlash`,`SHA-256 copied`)),e(`btn-reveal-file`)?.addEventListener(`click`,()=>{A.cfg&&A.task&&d(A.cfg,A.task.id)}),e(`btn-open-file`)?.addEventListener(`click`,()=>{A.cfg&&A.task&&u(A.cfg,A.task.id)})}function $(){document.documentElement.setAttribute(`data-theme`,A.theme);let e=document.getElementById(`pd-window`);if(!e)return;e.classList.toggle(`collapsed`,A.collapsed);let t=``,n=``;A.viewState===`capture`?(t=ie(),n=ae()):A.viewState===`progress`?(t=se(),n=ce()):(t=le(),n=function(){let e=A.extractedFiles.length>0?A.extractedFiles:[{name:A.task?.filename??A.filename,path:A.task?.final_path??A.folder,bytes:A.task?.total_bytes??0}];return`
    <div class="pd-right-pane">
      <div style="height:36px;padding:0 12px;border-bottom:1px solid var(--hairline);display:flex;align-items:center;justify-content:space-between;">
        <span style="font-weight:600;font-size:12px;">Completed File Breakdown</span>
        <span class="pill-green">${e.length} verified</span>
      </div>
      <div style="flex:1;overflow-y:auto;">
        <table class="tel-table">
          <thead><tr><th style="width:55%;">File</th><th style="width:22%;">Size</th><th style="width:23%;">Status</th></tr></thead>
          <tbody>
            ${e.map(e=>`<tr><td title="${y(e.path)}">${y(e.name)}</td><td class="mono">${b(e.bytes)}</td><td><span class="pill-green">Done · Verified</span></td></tr>`).join(``)}
          </tbody>
        </table>
      </div>
      <div class="pd-right-footer">
        <span class="mono" style="font-size:11px;color:var(--text-muted);">SQLite WAL checkpoint committed</span>
        <span class="mono" style="font-size:11px;color:var(--status-green-text);">Integrity 100%</span>
      </div>
    </div>
  `}()),e.innerHTML=`
    <div class="pd-titlebar">
      <div class="title-left">
        <img src="icons/icon48.png" width="18" height="18" alt="PD" />
        <span class="title-text">PD Manager — ${A.viewState===`capture`?`Download Capture`:A.viewState===`progress`?`Active Download`:`Download Complete`}</span>
      </div>
      <div class="title-right">
        <button id="btn-theme-toggle" class="btn btn-sm">${A.theme===`light`?`Dark`:`Light`}</button>
        <button id="title-collapse-btn" class="btn-icon" title="${A.collapsed?`Expand Inspector`:`Collapse Inspector`}">${k.sidebar}</button>
      </div>
    </div>
  <div class="pd-body">${t}${n}</div>`,ue()}async function de(){try{let e=await new Promise(e=>{chrome.runtime.sendMessage({type:`pd_ensure_bridge`},t=>{chrome.runtime.lastError?e(void 0):e(t)})});if(e?.ok&&e.config)return e.config}catch{}return i()}document.addEventListener(`click`,()=>{A.recentOpen&&(A.recentOpen=!1,$())}),async function(){let t=new URLSearchParams(window.location.search);if(A.captureId=t.get(`captureId`)??``,A.taskId=t.get(`taskId`)??``,A.taskId){A.viewState=`progress`,$();try{A.cfg=await de(),A.appSettings=await f(A.cfg),A.theme=A.appSettings.dark_theme?`dark`:`light`,A.speedCapMBs=A.appSettings.global_limit_bps?Math.round(A.appSettings.global_limit_bps/_):0;let t=(await e(A.cfg)).find(e=>e.id===A.taskId);t&&V(t),B(A.taskId)}catch(e){F(String(e),`#B91C1C`)}}else chrome.runtime.sendMessage({type:`pd_get_capture_session`,captureId:A.captureId},async e=>{if(!e?.ok||!e.config){if(A.captureId&&e?.missingSession){window.close();return}A.probing=!1,A.probeError=e?.error||`Could not reach PD Manager daemon.`,$();return}A.cfg=e.config;let t=e.session;if(t){A.url=t.url,A.originPageUrl=t.originPageUrl??``;let e=(t.filename??``).trim();A.initialSuggestedFilename=e,A.filenameCustomized=!1;let n=t.url.split(/[?#]/)[0].split(`/`).pop()||``;A.filename=e||(n.length>64?`${n.slice(0,48)}...`:n)||`download.bin`,A.headers=t.headers??{}}try{A.appSettings=await f(A.cfg),A.theme=A.appSettings.dark_theme?`dark`:`light`,A.folder=A.appSettings.default_save_dir,z(),A.threadsCount=A.appSettings.default_connections||16,A.speedCapMBs=A.appSettings.global_limit_bps?Math.round(A.appSettings.global_limit_bps/_):0}catch{}$(),await te()})}();