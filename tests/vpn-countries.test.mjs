// Country picker, server switching, failover and batch import.
// Pure logic from the real src/vpn-countries.ts (Node strips the
// types), plus wiring checks across shell and backend.
// Run: node tests/vpn-countries.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { groupByCountry, nextServer } from "../src/vpn-countries.ts";

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), "utf8");
const p = (id, country, needsReimport = false) => ({ id, country, needsReimport });
const list = [p("x", null), p("s1", "SG"), p("j1", "JP"), p("j2", "JP", true), p("j3", "JP")];

assert.deepEqual(
  groupByCountry(list, "id", "Lainnya").map((g) => [g.label, g.profiles.map((q) => q.id)]),
  [["Jepang", ["j1", "j2", "j3"]], ["Singapura", ["s1"]], ["Lainnya", ["x"]]],
);
assert.deepEqual(groupByCountry([], "en", "Other"), []);

assert.equal(nextServer(list, "j1").id, "j3"); // j2 needs re-import
assert.equal(nextServer(list, "j3").id, "j1"); // wraps
assert.equal(nextServer(list, "s1"), null);
assert.equal(nextServer(list, null), null);

const lib = read("src-tauri/src/lib.rs");
const main = read("src/main.ts");
const html = read("index.html");
const handlers = lib.slice(lib.indexOf("generate_handler!["));
for (const command of ["import_profiles", "pick_conf_files", "set_auto_failover"]) {
  assert.ok(handlers.includes(`${command},`), `${command} not registered`);
  assert.ok(main.includes(`"${command}"`), `${command} not used by the shell`);
}
for (const id of ["country-select", "next-server", "set-auto-failover"]) {
  assert.ok(html.includes(`id="${id}"`), `missing #${id}`);
}

// Failover blocks nothing open: it only requests the VPN route again,
// guarded by the generation it started from.
const start = lib.indexOf("fn try_failover(");
const failover = lib.slice(start, lib.indexOf("\nfn monitor_loop("));
assert.ok(failover.includes("request_route_decided_if(app.clone(), Some(generation)"));
assert.ok(!/set_mode|RoutePref::Direct/.test(failover));
console.log("PASS vpn countries, failover and batch import");
