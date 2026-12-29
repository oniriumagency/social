#!/usr/bin/env node
// Descarga de Overture Maps los límites administrativos de una ciudad (F1-T06, docs/07 §2).
// Lee por rangos el almacenamiento público de Overture: baja solo los grupos de filas que
// tocan el rectángulo de la ciudad, no el planeta entero.
//
//   pnpm zones:fetch <ciudad>   (tools/zone-pipeline/cities/<ciudad>.json)
//
// Escribe target/zones/<ciudad>.geojson, que no entra al repositorio. La versión de los datos
// está fijada en el archivo de la ciudad, para que el resultado se pueda repetir.
// Detrás de un proxy: NODE_USE_ENV_PROXY=1.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { asyncBufferFromUrl, parquetMetadataAsync, parquetReadObjects } from "hyparquet";
import { compressors } from "hyparquet-compressors";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const BUCKET = "https://overturemaps-us-west-2.s3.us-west-2.amazonaws.com";
const COLUMNS = ["division_id", "subtype", "class", "names", "country", "sources", "geometry"];

const slug = process.argv[2];
if (!slug || !/^[a-z0-9-]+$/.test(slug)) {
  console.error("uso: zones-fetch <ciudad>");
  process.exit(2);
}
const city = JSON.parse(
  readFileSync(join(root, "tools", "zone-pipeline", "cities", `${slug}.json`), "utf8"),
);
const [xmin, ymin, xmax, ymax] = city.bbox;

/** Archivos de `division_area` de la versión fijada. */
async function listFiles(release) {
  const prefix = `release/${release}/theme=divisions/type=division_area/`;
  const res = await fetch(`${BUCKET}/?list-type=2&prefix=${encodeURIComponent(prefix)}`);
  if (!res.ok) throw new Error(`Overture respondió ${res.status} al listar ${release}`);
  const keys = [...(await res.text()).matchAll(/<Key>([^<]+\.parquet)<\/Key>/g)].map((m) => m[1]);
  if (keys.length === 0) throw new Error(`la versión ${release} de Overture ya no está publicada`);
  return keys;
}

/** ¿Puede el grupo de filas tener algo de este país dentro del rectángulo? */
function mayMatch(group) {
  const stats = Object.fromEntries(
    group.columns.map((c) => [c.meta_data.path_in_schema.join("."), c.meta_data.statistics]),
  );
  // Sin estadísticas no se puede descartar.
  const min = (name) => stats[name]?.min_value;
  const max = (name) => stats[name]?.max_value;
  return !(
    min("country") > city.country ||
    max("country") < city.country ||
    min("bbox.xmin") > xmax ||
    max("bbox.xmax") < xmin ||
    min("bbox.ymin") > ymax ||
    max("bbox.ymax") < ymin
  );
}

async function readFile(key) {
  const file = await asyncBufferFromUrl({ url: `${BUCKET}/${key}` });
  const metadata = await parquetMetadataAsync(file);
  const rows = [];
  let rowStart = 0;
  for (const group of metadata.row_groups) {
    const rowEnd = rowStart + Number(group.num_rows);
    if (mayMatch(group)) {
      rows.push(
        ...(await parquetReadObjects({
          file,
          metadata,
          compressors,
          columns: [...COLUMNS, "bbox"],
          rowStart,
          rowEnd,
        })),
      );
    }
    rowStart = rowEnd;
  }
  return rows.filter(
    (r) =>
      r.country === city.country &&
      r.bbox.xmin <= xmax &&
      r.bbox.xmax >= xmin &&
      r.bbox.ymin <= ymax &&
      r.bbox.ymax >= ymin,
  );
}

const keys = await listFiles(city.overture);
const rows = (await Promise.all(keys.map(readFile))).flat();
// Orden fijo: el mismo dato da siempre el mismo archivo.
rows.sort((a, b) => (a.division_id < b.division_id ? -1 : a.division_id > b.division_id ? 1 : 0));

const features = rows.map((r) => ({
  type: "Feature",
  geometry: r.geometry,
  properties: {
    division_id: r.division_id,
    subtype: r.subtype,
    class: r.class,
    name: r.names?.primary ?? "",
    common: r.names?.common ?? {},
    licenses: [...new Set((r.sources ?? []).map((s) => `${s.dataset}: ${s.license}`))].sort(),
  },
}));
const outDir = join(root, "target", "zones");
mkdirSync(outDir, { recursive: true });
const out = join(outDir, `${slug}.geojson`);
writeFileSync(out, JSON.stringify({ type: "FeatureCollection", features }));
console.log(`zones-fetch: ${features.length} límites de ${city.name} en ${out}`);
