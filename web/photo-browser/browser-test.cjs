const {chromium}=require("playwright"),fs=require("node:fs"),path=require("node:path"),http=require("node:http"),assert=require("node:assert/strict");const root=path.join(__dirname,"site"),prod=process.argv.includes("--production");

async function checkImportRaces(browser,url,viewport){
  const p=await browser.newPage({viewport});
  try{
    const errors=[];p.on("pageerror",e=>errors.push(e.message));
    await p.addInitScript(()=>{
      const decode=window.createImageBitmap.bind(window),pending=new Map(),settled=new Set();
      window.__pendingPhoto=name=>pending.has(name);
      window.__photoSettled=name=>settled.has(name);
      window.__releasePhoto=(name,reject=false)=>{
        const start=pending.get(name);if(!start)throw Error("missing held decode "+name);
        pending.delete(name);start(reject);
      };
      window.createImageBitmap=(file,...args)=>new Promise((resolve,reject)=>{
        pending.set(file.name,async fail=>{
          try{if(fail)throw Error("deliberate stale decode failure");resolve(await decode(file,...args))}
          catch(e){reject(e)}finally{settled.add(file.name)}
        });
      });
    });
    await p.goto(url);
    await p.waitForFunction(()=>document.querySelector("#digest").textContent.startsWith("SHA256"));
    const png=async(w,h,color)=>{
      const b64=await p.evaluate(({w,h,color})=>{const c=document.createElement("canvas");c.width=w;c.height=h;const x=c.getContext("2d");x.fillStyle=color;x.fillRect(0,0,w,h);return c.toDataURL("image/png").split(",")[1]},{w,h,color});
      return Buffer.from(b64,"base64");
    };
    const first=await png(31,29,"red"),second=await png(43,37,"blue");
    const choose=async(name,buffer)=>{
      await p.locator("#file").setInputFiles({name,mimeType:"image/png",buffer});
      await p.waitForFunction(name=>window.__pendingPhoto(name),name);
    };
    const release=async(name,fail=false)=>{
      await p.evaluate(({name,fail})=>window.__releasePhoto(name,fail),{name,fail});
      await p.waitForFunction(name=>window.__photoSettled(name),name);
      await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    };
    await choose("old.png",first);await choose("new.png",second);
    await release("new.png");
    assert.equal(await p.locator("#dims").textContent(),"43 × 37");
    assert.equal(await p.locator("#sourceName").textContent(),"Local image (not uploaded)");
    const newerOriginal=await p.locator("#before").evaluate(c=>c.toDataURL());
    await release("old.png");
    assert.equal(await p.locator("#dims").textContent(),"43 × 37","stale decode replaced the latest source");
    assert.equal(await p.locator("#before").evaluate(c=>c.toDataURL()),newerOriginal);
    await choose("stale-failure.png",first);
    await p.locator("#sample").click();
    await release("stale-failure.png",true);
    assert.equal(await p.locator("#sourceName").textContent(),"Synthetic color study");
    assert.equal(await p.locator("#dims").textContent(),"600 × 400");
    assert.match(await p.locator("#status").textContent(),/Native grade rendered/,"stale rejection replaced current status");
    assert.deepEqual(errors,[]);
  }finally{await p.close()}
}

(async()=>{let server,browser;try{if(!prod){server=http.createServer((req,res)=>{const f=path.join(root,req.url==="/"?"index.html":req.url);if(!f.startsWith(root+path.sep)||!fs.existsSync(f)){res.writeHead(404).end();return}res.writeHead(200,{"Content-Type":{".html":"text/html",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm"}[path.extname(f)]||"application/octet-stream"});fs.createReadStream(f).pipe(res)});await new Promise(r=>server.listen(0,"127.0.0.1",r))}
const url=prod?"https://aneesh495.github.io/cutline-studio/":"http://127.0.0.1:"+server.address().port+"/";
if(prod){for(let i=0;i<15;i++){const r=await fetch(url+"app.js?check="+Date.now());if(r.ok&&await r.text()===fs.readFileSync(path.join(root,"app.js"),"utf8"))break;if(i===14)throw Error("Exact deployed app mismatch");await new Promise(r=>setTimeout(r,3000))}}
browser=await chromium.launch();const p=await browser.newPage({viewport:{width:1300,height:850},acceptDownloads:true});let errors=[];p.on("pageerror",e=>errors.push(e.message));await p.goto(url);await p.waitForFunction(()=>document.querySelector("#digest").textContent.startsWith("SHA256"),{},{timeout:60000});const get=()=>p.locator("#digest").textContent();const baseline=await get();const original=await p.locator("#before").evaluate(c=>c.toDataURL());await p.locator("#preset").selectOption("1");await p.waitForFunction(x=>document.querySelector("#digest").textContent!==x,baseline);const grayscale=await get();assert.notEqual(grayscale,baseline);assert.equal(await p.locator("#before").evaluate(c=>c.toDataURL()),original);await p.locator("#mask").check();await p.locator("#apply").click();await p.waitForFunction(x=>document.querySelector("#digest").textContent!==x,grayscale);const masked=await get();assert.notEqual(masked,grayscale);await p.locator(".viewer").click({position:{x:60,y:60}});await p.waitForFunction(x=>document.querySelector("#digest").textContent!==x,masked);const dl=p.waitForEvent("download");await p.locator("#save").click();const d=await dl;const bytes=fs.readFileSync(await d.path());assert.equal(bytes.subarray(0,8).toString("hex"),"89504e470d0a1a0a");await p.locator("#reset").click();await p.waitForFunction(x=>document.querySelector("#digest").textContent===x,baseline);await p.locator("#compare").press("Home");await p.locator("#compare").press("ArrowRight");assert.equal(await p.locator("#compare").inputValue(),"1");assert.match(await p.locator("#after").evaluate(c=>c.style.clipPath),/1%\)$/);await p.setViewportSize({width:390,height:844});assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await p.locator("#file").setInputFiles({name:"grade.png",mimeType:"image/png",buffer:bytes});await p.waitForFunction(()=>document.querySelector("#sourceName").textContent==="Local image (not uploaded)"&&document.querySelector("#status").textContent.includes("Native grade rendered"));assert.equal(await p.locator("#dims").textContent(),"600 × 400");assert.notEqual(await p.locator("#before").evaluate(c=>c.toDataURL()),original);assert.deepEqual(errors,[]);await checkImportRaces(browser,url,{width:1300,height:850});await checkImportRaces(browser,url,{width:390,height:844});console.log((prod?"Production":"Candidate")+" actual native photo WASM: preset, local mask, retained source, reset, export, compare, mobile.");}finally{await browser?.close();server?.close()}})().catch(e=>{console.error(e);process.exit(1)});
