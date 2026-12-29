/* Logic-only tests. No browser, no DLL or game execution. Run: node tools/test_layout_editor.cjs */
const vm=require("node:vm"), fs=require("node:fs"), path=require("node:path"), assert=require("node:assert/strict");
const root=path.resolve(__dirname,"..");
const context=vm.createContext({window:{},document:{querySelector:()=>null,readyState:"loading",addEventListener:()=>{}},
  location:{href:"file:///layout_editor.html"},URL,console,t:(key)=>"# "+key});
for(const f of ["catalog.js","app.js"]) vm.runInContext(require("./editor_source.cjs")(f),context);
const go=code=>vm.runInContext(code,context);
go('mountMetric=()=>false; resetGridDom=()=>{}; applyThemeFromState=()=>{}; render=()=>{}; catalog=window.LAYOUT_CATALOG; catalogByKey=new Map(catalog.map(e=>[e.key,e]));');
const blank='JSON.stringify(state.sections.map(s=>[s.name,s.gridCols,s.gridRows,s.tiles.length]))';
const expectedBlank=JSON.stringify([["minimalist",8,1,0],["extended",8,1,0]]);
assert.equal(go(blank),expectedBlank);
assert.equal(go('globalGridColumns()'),8);
assert.ok(go('collectLayoutExportErrors().length')>0);
context.document.getElementById=()=>null;
go('els.catalogCount={textContent:""}; buildPalette=()=>{}; initStylePickers=()=>{}; bindEvents=()=>{}; syncConfigInputs=()=>{}; loadOverlayConfig=()=>Promise.resolve(); init()');
assert.equal(go(blank),expectedBlank);
function importPreset(name) {
  context.preset=fs.readFileSync(path.join(root,"layouts",name),"utf8");
  go('importToml(preset)');
}
importPreset("dashboard.toml");
assert.equal(go('state.sections.map(s=>s.name).join(",")'),'minimalist,extended');
assert.equal(go('state.sections.map(s=>s.tiles.length).join(",")'),'5,56'); // verified against the source below
assert.equal(go('catalog.length'),81);
assert.ok(go('catalog.some(e=>e.key==="path_of_the_dragon" && !e.countable)'));
assert.ok(go('METRICS.some(m=>m.id==="pb") && METRICS.some(m=>m.id==="nbtries")'));
assert.equal(go('createDefaultState().sections.map(s=>s.name).join(",")'),'minimalist,extended');
assert.equal(go('collectLayoutExportErrors().length'),0);
const before=go('JSON.stringify(state.sections.map(s=>s.tiles.map(({_id,...t})=>t)))');
const exported=go('exportToml()');
// Execute the real browser download function with a stub anchor/Blob/URL.
let downloaded,clicked=false,revoked=false;
context.Blob=class{constructor(parts,options){this.parts=parts;this.options=options;}};
context.URL={createObjectURL(blob){assert.equal(blob.parts[0],exported);return "blob:test";},revokeObjectURL(url){assert.equal(url,"blob:test");revoked=true;}};
context.document.createElement=tag=>{assert.equal(tag,"a");return {click(){downloaded=this.download;clicked=true;}};};
go('downloadToml()');
assert.equal(downloaded,"layout.toml");
assert.ok(clicked && revoked);
context.URL=URL;
assert.ok(exported.indexOf('default_section')<exported.indexOf('[grid]'));
go('importToml(exportToml())');
assert.equal(go('JSON.stringify(state.sections.map(s=>s.tiles.map(({_id,...t})=>t)))'),before);
go('state.default_section="extended"; state.sections[1].tiles[6].icon="tower_key"; state.sections[1].tiles[0].label="test # \\"quote\\""; importToml(exportToml())');
assert.equal(go('state.default_section'),'extended');
assert.equal(go('state.sections[1].tiles[6].icon'),'tower_key');
assert.equal(go('state.sections[1].tiles[0].label'),'test # "quote"');
go('state.sections[1].tiles.push(createTile("metric",{id:"ng_cycle"},0,10))');
assert.equal(go('collectLayoutExportErrors().length'),0);
go('state.sections[1].tiles.push(createTile("metric",{id:"ng_cycle"},0,10))');
assert.ok(go('collectLayoutExportErrors().length')>0);
go('state.sections[1].tiles.pop(); state.sections[1].tiles.at(-1).row=32');
assert.ok(go('collectLayoutExportErrors().length')>0);
go('state.grid.gap=33');
assert.ok(go('collectLayoutExportErrors().length')>0);
if(process.argv[2]) fs.writeFileSync(process.argv[2],exported);
importPreset("french_challenge.toml");
assert.equal(go(blank),JSON.stringify([["minimalist",9,1,6],["extended",9,9,66]]));
assert.equal(go('collectLayoutExportErrors().length'),0);
const french=go('exportToml()');
const frenchBefore=go('JSON.stringify(state.sections.map(s=>s.tiles.map(({_id,...t})=>t)))');
go('importToml(exportToml())');
assert.equal(go('JSON.stringify(state.sections.map(s=>s.tiles.map(({_id,...t})=>t)))'),frenchBefore);
if(process.argv[3]) fs.writeFileSync(process.argv[3],french);
go('state=createDefaultState()');
assert.equal(go(blank),expectedBlank);
console.log("PASS: blank initial grids and both presets; DS3 catalog, import/export round trip, default section, icons, escaped labels, overlap, bounds validation and download filename.");
