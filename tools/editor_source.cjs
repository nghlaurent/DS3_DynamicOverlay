const fs=require("node:fs"),path=require("node:path");
module.exports=name=>fs.readFileSync(path.resolve(__dirname,"../layout_editor_assets",name),"utf8");
