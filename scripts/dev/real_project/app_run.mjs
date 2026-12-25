#!/usr/bin/env node
// Run the development version on a real project and say what it did.
//
//   node scripts/dev/real_project/app_run.mjs --app <connectome executable> \
//       --engine <rrflow executable> --project <directory> --output <new directory> \
//       [--minutes 20] [--edit <file in the project, a Rust source>]
//
// It starts the Connectome desktop app with the given engine, adds the project
// the way a person does (Start local RRFlow, Add project, Install and open),
// waits while the engine reads the project (until Home says the reading pass
// finished, with files read, at two looks in a row, or the minutes run out),
// asks it for its counts and one text search, and writes `report.json` and
// screenshots into the output directory.
//
// The script reads Home and never navigates: a person may be using the window.
// If they leave Home, each look records where the window is, and the run ends
// by its minutes.
//
// With `--edit`, once the engine has read its first files the script appends
// one function with a name of its own to that file, and the run has finished
// only when the engine also answers for that name: an edit made while the
// engine reads is learned.
//
// It goes on only in a preview build, which keeps its data in
// `RRFlow/ConnectomePreview` and never in a person's own `RRFlow/Connectome`.
// The window's title says which build it is; any other title stops the app
// before anything is clicked. By then the app has started and read its own
// settings, so give this script a preview build.
// The engine is copied into the output directory, and the instance registry and
// the browser profile live there too, so nothing of the person's is written.
// It stops only the app it started.
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const PORT = 9357;

export function parseArguments(argv) {
	const values = { minutes: "20" };
	for (let index = 0; index < argv.length; index += 2) {
		const name = argv[index];
		if (!name?.startsWith("--") || argv[index + 1] === undefined) throw new Error(`unreadable argument ${name}`);
		values[name.slice(2)] = argv[index + 1];
	}
	for (const required of ["app", "engine", "project", "output"]) {
		if (!values[required]) throw new Error(`--${required} is required`);
	}
	const minutes = Number(values.minutes);
	if (!Number.isFinite(minutes) || minutes <= 0) throw new Error("--minutes must be a positive number");
	return { ...values, minutes };
}

/** A preview build names itself in its window title; any other build is refused. */
export function isPreviewTitle(title) {
	return typeof title === "string" && title.includes("Connectome Preview");
}

/**
 * The engine has finished reading when Home said so at the last two looks and
 * files are read. A count that only holds still is not enough: it also holds
 * still while the engine lists the files again.
 */
export function finishedReading(looks) {
	if (looks.length < 2) return false;
	return looks.slice(-2).every(
		(look) => typeof look.parsed === "number" && look.parsed > 0 && /\bfinished\b/i.test(look.shown),
	);
}

/** One Rust function nobody else has named, to append to a source file. */
export function probe(now) {
	const name = `rrflow_dev_run_probe_${now}`;
	return { name, text: `\n#[allow(dead_code)]\nfn ${name}() {}\n` };
}

/** The number a `COUNT(*) AS n` answer holds, or the answer itself when it holds none. */
export function countOf(answer) {
	const cell = answer?.rows?.[0]?.n;
	const value = Number(typeof cell === "object" && cell !== null ? cell.value : cell);
	return cell !== undefined && cell !== null && Number.isFinite(value) ? value : answer;
}

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

async function run(options) {
	const output = resolve(options.output);
	if (existsSync(output)) throw new Error(`${output} exists; give a new directory`);
	const app = resolve(options.app);
	const project = resolve(options.project);
	if (!existsSync(project)) throw new Error(`${project} does not exist`);
	mkdirSync(join(output, "engine"), { recursive: true });
	const engine = join(output, "engine", process.platform === "win32" ? "rrflow.exe" : "rrflow");
	copyFileSync(resolve(options.engine), engine);

	const { chromium } = createRequire(join(ROOT, "connectome", "package.json"))("@playwright/test");
	const environment = {
		...process.env,
		PATH: `${dirname(engine)}${process.platform === "win32" ? ";" : ":"}${process.env.PATH}`,
		RRFLOW_DEV_ENGINE: engine,
		RRFLOW_INSTANCE_REGISTRY: join(output, "registry"),
		WEBVIEW2_USER_DATA_FOLDER: join(output, "webview2"),
		WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
	};
	const report = { app, engine, project, started: new Date().toISOString(), steps: [], counts: [], answers: {} };
	const looks = [];
	let edit = null;
	if (options.edit) {
		edit = { file: join(project, options.edit), ...probe(Date.now()), made_at_seconds: null, learned_at_seconds: null };
		if (!existsSync(edit.file)) throw new Error(`${edit.file} does not exist`);
		report.edit = edit;
	}
	const step = (name, extra = {}) => {
		const entry = { name, seconds: Math.round((Date.now() - began) / 1000), ...extra };
		report.steps.push(entry);
		console.log(JSON.stringify(entry));
	};
	const began = Date.now();
	const child = spawn(app, [], { env: environment, stdio: "ignore" });
	let page;
	try {
		for (let attempt = 0; attempt < 60 && !page; attempt++) {
			try {
				page = (await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`)).contexts()[0]?.pages()[0];
			} catch {}
			if (!page) await wait(1000);
		}
		if (!page) throw new Error("the app opened no window within 60 seconds");
		page.setDefaultTimeout(60000);
		await wait(3000);
		const title = await page.evaluate(async () => {
			const tauri = window.__TAURI_INTERNALS__;
			return tauri.invoke("plugin:window|title", { label: tauri.metadata.currentWindow.label });
		});
		if (!isPreviewTitle(title)) {
			throw new Error(`the window is titled "${title}": not a preview build; build it with VITE_CONNECTOME_PREVIEW=true`);
		}
		step("window open", { title });
		await page.getByRole("button", { name: "Start local RRFlow", exact: true }).click();
		const dialog = page.getByRole("dialog", { name: "Projects", exact: true });
		await dialog.getByLabel("Project directory").fill(project);
		await dialog.getByRole("button", { name: "Add project", exact: true }).click();
		const install = dialog.getByRole("button", { name: "Install and open RRFlow" });
		await install.waitFor({ timeout: 600000 });
		step("plan shown");
		await page.screenshot({ path: join(output, "plan.png") });
		await install.click();
		await dialog.waitFor({ state: "hidden", timeout: 600000 });
		step("installed and opened");

		const profile = page.url().replace(/.*\/runtime\/([^/?#]+).*/, "$1");
		const ask = (query) =>
			page.evaluate(
				async ([profile, query]) => {
					try {
						const answer = await window.__TAURI_INTERNALS__.invoke("rrd_query", { profile, request: { query } });
						return { rows: (answer.rows ?? []).slice(0, 5).map((row) => row.values ?? row.cells ?? row), returned: answer.returned_rows };
					} catch (error) {
						return { refused: String(error?.message ?? JSON.stringify(error)).slice(0, 400) };
					}
				},
				[profile, query],
			);
		const count = async (kind) => {
			return countOf(await ask(`FROM record:${kind} AT VALID ${Date.now()} KNOWN HEAD PROJECT COUNT(*) AS n`));
		};
		const deadline = Date.now() + options.minutes * 60000;
		while (Date.now() < deadline) {
			await wait(20000);
			const parsed = await count("source-parse");
			report.counts.push(parsed);
			// What a person sees on the project's first screen at this moment.
			const shown = await page
				.getByRole("region", { name: "Reading this project" })
				.innerText({ timeout: 5000 })
				.then((text) => text.replace(/\s+/g, " ").trim())
				.catch(() => `not shown: the window is at ${new URL(page.url()).pathname}`);
			if (report.counts.length === 1) await page.screenshot({ path: join(output, "home-early.png") });
			looks.push({ parsed, shown });
			step("files read", { parsed, shown });
			const seconds = Math.round((Date.now() - began) / 1000);
			if (edit && edit.made_at_seconds === null && typeof parsed === "number" && parsed > 0) {
				appendFileSync(edit.file, edit.text);
				edit.made_at_seconds = seconds;
				step("edit made", { file: options.edit, symbol: edit.name });
			} else if (edit && edit.made_at_seconds !== null && edit.learned_at_seconds === null) {
				const found = await ask(
					`FROM record:source-symbol AT VALID ${Date.now()} KNOWN HEAD WHERE name = "${edit.name}" PROJECT path LIMIT 1`,
				);
				if (found.rows?.length === 1) {
					edit.learned_at_seconds = seconds;
					step("edit learned", { path: found.rows[0].path });
				}
			}
			if (finishedReading(looks) && (!edit || edit.learned_at_seconds !== null)) break;
		}
		report.finished_reading = finishedReading(looks);
		report.answers.files = await count("source-parse");
		report.answers.symbols = await count("source-symbol");
		// The totals Home shows: one grouped read of the per-file records, which
		// answers where a count of every symbol record may not.
		report.answers.totals = await ask(
			`FROM record:source-parse AT VALID ${Date.now()} KNOWN HEAD PROJECT status, COUNT(*) AS files, SUM(symbols) AS symbols, SUM(chunks) AS chunks GROUP BY status`,
		);
		report.answers.chunks = await count("source-chunk");
		report.answers.text_search = await ask(
			`FROM record:source-chunk AT VALID ${Date.now()} KNOWN HEAD WHERE text MATCH "attunement follow" PROJECT path LIMIT 5`,
		);
		await page.screenshot({ path: join(output, "home.png") });
		step("asked");
	} catch (error) {
		report.failed = String(error.message).slice(0, 800);
		await page?.screenshot({ path: join(output, "failed.png") }).catch(() => {});
	} finally {
		if (process.platform === "win32") spawnSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
		else child.kill();
		report.seconds = Math.round((Date.now() - began) / 1000);
		writeFileSync(join(output, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
		console.log(JSON.stringify({ report: join(output, "report.json"), failed: report.failed ?? null }));
	}
	return report.failed ? 1 : 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	try {
		process.exit(await run(parseArguments(process.argv.slice(2))));
	} catch (error) {
		console.error(`real project run: ${error.message}`);
		process.exit(1);
	}
}
