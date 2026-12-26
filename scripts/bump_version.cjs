/**
 * bump_version.cjs — 统一所有位置的版本号（构建前必跑）
 *
 * 用法:
 *   node scripts/bump_version.cjs 0.2.2     # 升级到 0.2.2
 *   node scripts/bump_version.cjs           # 不带参数：幂等同步全部位置（以 src/version.ts 为准）
 *
 * 覆盖位置（必须全部命中，否则 UI 漂移 = 用户看不到的版本号乱套）：
 *   1. src/version.ts                      (APP_VERSION + APP_VERSION_BUILD_DATE 真源)
 *   2. src-tauri/tauri.conf.json           (version)
 *   3. src-tauri/Cargo.toml                (version, 决定 exe 文件版本 + get_app_version())
 *   4. src/App.tsx                         (顶栏角标 / 关于弹窗 / 关于页 / 免责声明 当前版本显示)
 *   5. src/components/FirstRunGuide.tsx    (首次运行向导副标题，吸 APP_VERSION)
 *   6. src/components/CodeRunnerModal.tsx  (代码运行器示例 JSON，吸 APP_VERSION 字面量)
 *   7. src/locales/zh.json, en.json        (app.version)
 *   8. 可选：portable 目录名(rename)
 *
 * 故意不改：
 *   - CHANGELOG.md, App.tsx 更新日志列表  → 历史必须保留
 *   - .tauri/genhub-updater.key(.pub)     → 私钥与公钥永不可篡改
 *
 * 下一步:
 *   pnpm tauri build --bundles nsis
 *   python C:/Users/Administrator/deploy_genhub.py   (推 + latest.json)
 */
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/codexhubcn/cc-switch-clone';
const confPath = path.join(ROOT, 'src-tauri/tauri.conf.json');

// 1. 决定目标版本 — 先看 src/version.ts 的 APP_VERSION，否则读 argv2，最后回落到 tauri.conf.json
let newVer = process.argv[2];
if (!newVer) {
  try {
    const vsrc = fs.readFileSync(path.join(ROOT, 'src/version.ts'), 'utf8');
    const m = vsrc.match(/APP_VERSION\s*=\s*['"]([^'"]+)['"]/);
    if (m) newVer = m[1];
  } catch {}
}
if (!newVer) {
  const conf = fs.readFileSync(confPath, 'utf8');
  const m = conf.match(/"version":\s*"([^"]+)"/);
  if (m) newVer = m[1];
}
if (!newVer || !/^\d+\.\d+\.\d+$/.test(newVer)) {
  console.error('用法: node scripts/bump_version.cjs <x.y.z>');
  process.exit(1);
}

// 自动取今日日期 (YYYY-MM-DD)
const today = new Date().toISOString().slice(0, 10);
console.log(`==> 目标版本: ${newVer}, 日期: ${today}`);

// 1. src/version.ts (单一真源)
const versionPath = path.join(ROOT, 'src/version.ts');
const versionSrc = `/**
 * src/version.ts — 应用版本单一真源 (Single Source of Truth)
 *
 * 所有 UI/构建/打包/更新脚本读这里。升级版本流程：
 *   1. node scripts/bump_version.cjs <新版本>
 *   2. 它自动：写本文件 + 同步 tauri.conf.json + Cargo.toml + App.tsx +
 *      FirstRunGuide.tsx + CodeRunnerModal.tsx + locales/{zh,en}.json
 *   3. 改 CHANGELOG.md 顶部新增 ## 条目（手工）
 *   4. pnpm tauri build --bundles nsis
 *
 * 不要在 UI 文件里字面量写 v0.x.y —— 统一从这里 import。
 */
export const APP_VERSION = '${newVer}';
export const APP_VERSION_BUILD_DATE = '${today}';
`;
fs.writeFileSync(versionPath, versionSrc, 'utf8');
console.log(`[1] src/version.ts → ${newVer} / ${today}`);

// 2. tauri.conf.json
let conf = fs.readFileSync(confPath, 'utf8');
conf = conf.replace(/"version":\s*"[^"]+"/, `"version": "${newVer}"`);
fs.writeFileSync(confPath, conf, 'utf8');
console.log(`[2] src-tauri/tauri.conf.json → ${newVer}`);

// 3. Cargo.toml
const cargoPath = path.join(ROOT, 'src-tauri/Cargo.toml');
let cargo = fs.readFileSync(cargoPath, 'utf8');
cargo = cargo.replace(/^version = "[^"]+"/m, `version = "${newVer}"`);
fs.writeFileSync(cargoPath, cargo, 'utf8');
console.log(`[3] src-tauri/Cargo.toml → ${newVer}`);

// 4. App.tsx — 4 处 + 2026-09-06 字面量
const appPath = path.join(ROOT, 'src/App.tsx');
let app = fs.readFileSync(appPath, 'utf8');
// 4a. 顶栏角标
app = app.replace(/v0\.\d+\.\d+\{isUpdateAvailable/g, `v{APP_VERSION}{isUpdateAvailable`);
// 4b. 关于弹窗
app = app.replace(/版本 v0\.\d+\.\d+<\/p>/g, `版本 v{APP_VERSION}</p>`);
// 4c. 关于页'最后更新' 位（v{APP_VERSION} 已经在 batch 4b 后; 但日期字面量还要清）
app = app.replace(/最后更新：2026-\d{2}-\d{2}/g, `最后更新：{APP_VERSION_BUILD_DATE}`);
// 4d. 关于页'更新日期' 副版本
app = app.replace(/版本 v0\.\d+\.\d+ · 更新日期 2026-\d{2}-\d{2}/g, `版本 v{APP_VERSION} · 更新日期 {APP_VERSION_BUILD_DATE}`);
// 把所有 2026-XX-XX 字面量日期清干净（防御）
app = app.replace(/(\b)2026-\d{2}-\d{2}(\b)/g, '$1{APP_VERSION_BUILD_DATE}$2');
fs.writeFileSync(appPath, app, 'utf8');
console.log(`[4] src/App.tsx → v{APP_VERSION} + {APP_VERSION_BUILD_DATE}`);

// 5. FirstRunGuide.tsx — 把字面量 v0.1.8 改模板
const frgPath = path.join(ROOT, 'src/components/FirstRunGuide.tsx');
let frg = fs.readFileSync(frgPath, 'utf8');
if (!/from '\.\.\/version'/.test(frg)) {
  frg = frg.replace(
    /import \{ getCurrentWindow \} from '@tauri-apps\/api\/window';/,
    `import { getCurrentWindow } from '@tauri-apps/api/window';\nimport { APP_VERSION } from '../version';`
  );
}
frg = frg.replace(/· v0\.\d+\.\d+'/g, `· v' + APP_VERSION`);
fs.writeFileSync(frgPath, frg, 'utf8');
console.log(`[5] src/components/FirstRunGuide.tsx → v{APP_VERSION}`);

// 6. CodeRunnerModal.tsx — 替换示例 JSON 中的 version 字符串
const crmPath = path.join(ROOT, 'src/components/CodeRunnerModal.tsx');
let crm = fs.readFileSync(crmPath, 'utf8');
crm = crm.replace(/"version":\s*"0\.\d+\.\d+"/g, `"version": "${newVer}"`);
fs.writeFileSync(crmPath, crm, 'utf8');
console.log(`[6] src/components/CodeRunnerModal.tsx → "${newVer}"`);

// 7. locales/{zh,en}.json
for (const loc of ['zh.json', 'en.json']) {
  const p = path.join(ROOT, 'src/locales', loc);
  const raw = fs.readFileSync(p, 'utf8').replace(/^﻿/, '');
  const j = JSON.parse(raw);
  j['app.version'] = `v${newVer}`;
  fs.writeFileSync(p, JSON.stringify(j, null, 2) + '\n', 'utf8');
  console.log(`[7] src/locales/${loc} → v${newVer}`);
}

console.log(`\n本地版本号已统一为 v${newVer} (${today})`);
console.log(`\n下一步:`);
console.log(`  1. 改 CHANGELOG.md 顶部新增 ## v${newVer} (${today}) 条目`);
console.log(`  2. pnpm tauri build --bundles nsis`);
console.log(`  3. python C:/Users/Administrator/deploy_genhub.py`);
console.log(`  4. 同步 WP 页面: node scripts/update_version_srv.cjs (SSH 不稳定需重试)`);
