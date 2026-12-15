import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'

const mode = process.argv[2]
if (!['dev', 'build'].includes(mode)) {
  console.error('Usage: node scripts/tauri-run.mjs <dev|build>')
  process.exit(1)
}

const rootDir = process.cwd()
const tauriDir = resolve(rootDir, 'src-tauri')
const bundleSrc = resolve(tauriDir, 'target/release/bundle')
const bundleDest = resolve(rootDir, 'bundles')

const tauriBin = process.platform === 'win32' ? 'npx.cmd' : 'npx'
const cargoBin = 'cargo'

const runResult = spawnSync(tauriBin, ['tauri', mode, ...process.argv.slice(3)], {
  cwd: rootDir,
  stdio: 'inherit'
})

if (mode === 'build' && runResult.status === 0 && existsSync(bundleSrc)) {
  rmSync(bundleDest, { recursive: true, force: true })
  cpSync(bundleSrc, bundleDest, { recursive: true })
  console.log(`\nCopied release bundles to ${bundleDest}`)
}

console.log('\nRunning cargo clean in src-tauri...')
spawnSync(cargoBin, ['clean'], {
  cwd: tauriDir,
  stdio: 'inherit'
})

process.exit(runResult.status ?? 0)
