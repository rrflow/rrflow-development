// Joined development proof on Windows. Build the preview desktop and stage RRD
// with connectome_dev.py --check before running this file from the engine repo.
import { spawn, spawnSync } from "node:child_process";
import { mkdir, mkdtemp, readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const ui = join(root, "connectome");
const { chromium, expect } = createRequire(join(ui, "package.json"))("@playwright/test");
const [desktop, engine] = process.argv.slice(2);
if (process.platform !== "win32" || !desktop || !engine) {
    throw new Error("Usage on Windows: node scripts/dev/schema_journey.mjs <preview connectome.exe> <staged rrflow.exe>");
}
const scratch = await mkdtemp(join(tmpdir(), "rrflow-schema-"));
const project = join(scratch, "project");
await mkdir(project);
console.log("Journey evidence:", scratch);
const profile = join(scratch, "webview");
const app = spawn(resolve(desktop), [], {
    env: { ...process.env, RRFLOW_DEV_ENGINE: resolve(engine),
        PATH: dirname(resolve(engine)) + ";" + process.env.PATH,
        RRFLOW_INSTANCE_REGISTRY: join(scratch, "registry"),
        WEBVIEW2_USER_DATA_FOLDER: profile,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0" },
    stdio: "ignore",
});
let page;
try {
    let port;
    await expect.poll(async () => {
        if (app.exitCode !== null) throw new Error("The preview closed before the webview was available");
        const value = await readFile(join(profile, "EBWebView", "DevToolsActivePort"), "utf8").catch(() => "");
        port = Number(value.split("\n")[0]);
        return port;
    }, { timeout: 60_000 }).toBeGreaterThan(0);
    const browser = await chromium.connectOverCDP("http://127.0.0.1:" + port);
    const context = browser.contexts()[0];
    page = context.pages()[0] ?? await context.waitForEvent("page");
    page.setDefaultTimeout(30_000);
    const button = (name) => page.getByRole("button", { name, exact: true });
    const tab = (name) => page.getByRole("tab", { name, exact: true });
    const projectRow = page.getByTestId("project-row").filter({
        has: page.getByText(project, { exact: true }),
    });
    await button("Manage project engines").first().click();
    await page.getByLabel("Project directory").fill(project);
    await button("Add project").click();
    await projectRow.getByRole("button", { name: "Install and open RRFlow" }).click({ timeout: 90_000 });
    await expect(page.getByRole("dialog", { name: "Project engines" })).toBeHidden({ timeout: 120_000 });
    await button("Labs").click();
    await tab("Query lab").click();
    await button("New query").click();
    const editor = page.locator(".cm-content").first();
    const run = async (program) => {
        await editor.click();
        await page.keyboard.press("Control+a");
        await page.keyboard.insertText(program);
        await button("Run query").first().click();
    };
    await run("BEGIN; DROP PARAM absent; COMMIT;");
    await expect(page.getByText(/no such parameter/i).first()).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: join(scratch, "refused.png") });
    await run("BEGIN; PARAM focus_limit VALUE 42; COMMIT;");
    await expect(page.getByText(/committed, 1 mutation/i).first()).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: join(scratch, "committed.png") });
    await tab("Parameters").click();
    await page.reload();
    await page.getByText("$focus_limit", { exact: true }).click();
    await expect(page.getByRole("textbox", { name: "Value", exact: true })).toHaveValue("42");
    await page.screenshot({ path: join(scratch, "readback.png") });
    await button("Manage project engines").first().click();
    // Removing this scratch project stops its owned engine and forgets the
    // preview connection. The project and its screenshots remain on disk.
    await projectRow.getByRole("button", { name: "Remove project" }).click();
    await page.getByRole("dialog", { name: "Remove this project from Connectome?" })
        .getByRole("button", { name: "Remove project" }).click();
    await expect(projectRow).toHaveCount(0);
    console.log("RRD refused the missing parameter, committed the correction, and returned 42 after reload.");
} catch (error) {
    if (page) {
        console.error("Stopped at", page.url());
        await page.screenshot({ path: join(scratch, "failure.png"), timeout: 3000 }).catch(() => {});
    }
    throw error;
} finally {
    if (app.pid && app.exitCode === null) {
        spawnSync("taskkill", ["/PID", String(app.pid), "/T", "/F"], { windowsHide: true });
    }
}
