import { chromium } from "playwright";
import { readFile } from "node:fs/promises";
import { spawn, execFileSync } from "node:child_process";

const WEB = process.env.KATZBOX_WEB || "http://127.0.0.1:5173";
const API = process.env.KATZBOX_API || "http://127.0.0.1:3000";
const FIXTURE = "var/multi-audio-test.mp4";
const LOCAL_MAIL = ".local-mail";

const username = `kbtest${Date.now()}`;
const email = `${username}@example.test`;
const password = "KatzBoxHlsTest!2026";
const title = `HLS regression ${Date.now()}`;

let browser;
let context;
let anonymousContext;
let webServer;
let uploadedVideoId = null;

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

async function waitForVerificationToken(previousToken) {
  const deadline = Date.now() + 30000;

  while (Date.now() < deadline) {
    try {
      const content = await readFile(LOCAL_MAIL, "utf8");
      const tokens = [...content.matchAll(/[?&]verify=([A-Za-z0-9_-]+)/g)]
        .map(match => match[1]);
      const token = tokens.find(value => value !== previousToken);
      if (token) return token;
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }

    await new Promise(resolve => setTimeout(resolve, 300));
  }

  throw new Error("Email verification token was not written to .local-mail.");
}

async function responseJson(response, label) {
  const body = await response.text();
  let data = {};
  try {
    data = body ? JSON.parse(body) : {};
  } catch {}

  assert(
    response.ok(),
    `${label}: HTTP ${response.status()} ${data.error || body.slice(0, 300)}`
  );
  return data;
}

async function ensureFrontend() {
  try {
    const response = await fetch(WEB);
    if (response.ok) return;
  } catch {}

  console.log("Starting frontend server...");
  webServer = spawn("python3", [
    "-m", "http.server", "5173", "--bind", "127.0.0.1"
  ], {
    cwd: "apps/web",
    stdio: "ignore"
  });

  for (let attempt = 0; attempt < 30; attempt++) {
    await new Promise(resolve => setTimeout(resolve, 500));
    try {
      const response = await fetch(WEB);
      if (response.ok) return;
    } catch {}
  }

  throw new Error("Could not start frontend server.");
}

async function registerAndSignIn(page) {
  let previousToken = null;
  try {
    const content = await readFile(LOCAL_MAIL, "utf8");
    previousToken = content.match(/[?&]verify=([A-Za-z0-9_-]+)/)?.[1] || null;
  } catch {}

  await page.goto(WEB, { waitUntil: "domcontentloaded" });
  await page.locator("#composeText").waitFor({ state: "visible", timeout: 10000 });

  await page.locator("#accountButton").click();
  await page.locator("#authSwitch").click();
  await page.locator("#authUsername").fill(username);
  await page.locator("#authEmail").fill(email);
  await page.locator("#authPassword").fill(password);
  await page.locator("#authSubmit").click();

  await page.waitForFunction(() => {
    const button = document.querySelector("#authSubmit")?.textContent || "";
    const error = document.querySelector("#authError")?.textContent?.trim() || "";
    return button.includes("Sign in") || error.length > 0;
  }, { timeout: 15000 });

  const registrationError = await page.locator("#authError").textContent();
  assert(!registrationError?.trim(), `Registration failed: ${registrationError}`);

  const token = await waitForVerificationToken(previousToken);
  await page.goto(`${WEB}/?verify=${encodeURIComponent(token)}`, {
    waitUntil: "domcontentloaded"
  });

  await page.getByText("Email verified", { exact: true }).waitFor({
    timeout: 15000
  });

  await page.locator("#verifiedSignIn").click();
  await page.locator("#authEmail").fill(email);
  await page.locator("#authPassword").fill(password);
  await page.locator("#authSubmit").click();

  await page.waitForFunction(() => {
    const account = document.querySelector("#accountButton")?.textContent?.trim() || "";
    const error = document.querySelector("#authError")?.textContent?.trim() || "";
    return account.startsWith("@") || error.length > 0;
  }, { timeout: 15000 });

  const account = await page.locator("#accountButton").textContent();
  assert(account?.trim().startsWith("@"), "Verified browser sign-in failed.");

  console.log("PASS: Temporary test account registered and verified.");
}

async function uploadFixture() {
  const buffer = await readFile(FIXTURE);
  const response = await context.request.post(`${API}/v1/videos`, {
    headers: { Origin: new URL(WEB).origin },
    multipart: {
      title,
      description: "Temporary automated HLS regression fixture.",
      visibility: "private",
      video_type: "normal",
      file: {
        name: "multi-audio-test.mp4",
        mimeType: "video/mp4",
        buffer
      }
    }
  });

  const data = await responseJson(response, "Video upload");
  uploadedVideoId = Number(data.video?.id);

  assert(
    Number.isSafeInteger(uploadedVideoId) && uploadedVideoId > 0,
    "Upload did not return a valid video ID."
  );

  console.log(`PASS: Private test video uploaded (ID ${uploadedVideoId}).`);
}

async function waitForProcessedVideo() {
  const deadline = Date.now() + 5 * 60 * 1000;

  while (Date.now() < deadline) {
    const response = await context.request.get(`${API}/v1/videos/mine`);
    const videos = await responseJson(response, "Owned video listing");
    const video = videos.find(item => Number(item.id) === uploadedVideoId);

    assert(video, "Uploaded video disappeared from the owner's library.");

    if (video.status === "failed") {
      throw new Error(
        `Video processing failed: ${video.processing_error || "No error details."}`
      );
    }

    if (video.status === "ready") {
      const manifest = await context.request.get(
        `${API}/v1/videos/${uploadedVideoId}/hls/master.m3u8`
      );
      if (manifest.ok()) {
        console.log("PASS: Video processing completed and HLS master is available.");
        return video;
      }
    }

    await new Promise(resolve => setTimeout(resolve, 2000));
  }

  throw new Error("Video did not become HLS-ready within five minutes.");
}

async function verifyPrivateEndpoints() {
  const masterUrl = `${API}/v1/videos/${uploadedVideoId}/hls/master.m3u8`;
  const streamUrl = `${API}/v1/videos/${uploadedVideoId}/stream`;

  const ownerManifest = await context.request.get(masterUrl);
  assert(ownerManifest.status() === 200, "Owner could not access private HLS manifest.");

  const ownerStream = await context.request.get(streamUrl, {
    headers: { Range: "bytes=0-31" }
  });
  assert(
    ownerStream.status() === 206,
    `Owner MP4 range fallback expected HTTP 206, received ${ownerStream.status()}.`
  );

  anonymousContext = await browser.newContext();

  const anonymousManifest = await anonymousContext.request.get(masterUrl);
  assert(
    anonymousManifest.status() === 404,
    `Anonymous HLS access should return 404, got ${anonymousManifest.status()}.`
  );

  const anonymousStream = await anonymousContext.request.get(streamUrl);
  assert(
    anonymousStream.status() === 404,
    `Anonymous MP4 access should return 404, got ${anonymousStream.status()}.`
  );

  console.log("PASS: Owner can access private HLS and MP4.");
  console.log("PASS: Anonymous HLS and MP4 access are rejected.");
}

async function verifyManifestsAndSegments() {
  const masterResponse = await context.request.get(
    `${API}/v1/videos/${uploadedVideoId}/hls/master.m3u8`
  );
  assert(masterResponse.status() === 200, "HLS master manifest failed.");

  const master = await masterResponse.text();
  assert(master.startsWith("#EXTM3U"), "Master manifest is not valid HLS.");

  const lines = master.split(/\r?\n/).map(line => line.trim()).filter(Boolean);
  const renditionUris = lines.filter(
    line => !line.startsWith("#") && line.includes("/hls/renditions/")
  );
  const audioUris = lines
    .map(line => line.match(/URI="([^"]+\/hls\/audio\/[^"]+)"/)?.[1])
    .filter(Boolean);

  assert(
    renditionUris.length >= 2,
    `Expected at least two HLS renditions, found ${renditionUris.length}.`
  );

  let checkedSegments = 0;

  for (const uri of renditionUris) {
    const playlistResponse = await context.request.get(new URL(uri, API).toString());
    assert(
      playlistResponse.status() === 200,
      `Rendition playlist failed: ${uri}`
    );

    const playlist = await playlistResponse.text();
    const segment = playlist.split(/\r?\n/)
      .map(line => line.trim())
      .find(line => line && !line.startsWith("#"));

    assert(segment, `Rendition has no media segment: ${uri}`);

    const segmentUrl = new URL(segment, new URL(uri, API)).toString();
    const segmentResponse = await context.request.get(segmentUrl);

    assert(
      segmentResponse.status() === 200,
      `HLS segment failed: ${segmentUrl}`
    );
    checkedSegments++;
  }

  for (const uri of audioUris) {
    const response = await context.request.get(new URL(uri, API).toString());
    assert(response.status() === 200, `Audio playlist failed: ${uri}`);
  }

  assert(checkedSegments >= 2, "Did not verify multiple rendition segments.");

  console.log(`PASS: Master manifest exposes ${renditionUris.length} renditions.`);
  console.log(`PASS: ${checkedSegments} rendition segments loaded successfully.`);
  if (audioUris.length) {
    console.log(`PASS: ${audioUris.length} separate audio playlists loaded.`);
  }
}

async function verifyBrowserPlayer(page, video) {
  const hlsResponses = [];
  page.on("response", response => {
    if (response.url().includes(`/v1/videos/${uploadedVideoId}/hls/`)) {
      hlsResponses.push({
        url: response.url(),
        status: response.status()
      });
    }
  });

  const opened = await page.evaluate(videoData => {
    if (typeof window.openVideoPlayer !== "function") return false;
    window.openVideoPlayer(videoData, false);
    return true;
  }, video);

  assert(opened, "Could not open the application's video player.");

  const settingsToggle = page.locator("#playerSettingsToggle");
  await settingsToggle.waitFor({ state: "visible", timeout: 10000 });
  await settingsToggle.click();

  await page.locator("#playerSettingsPopover").waitFor({
    state: "visible",
    timeout: 5000
  });

  const quality = page.locator("#playerQuality");
  await quality.waitFor({ state: "visible", timeout: 10000 });

  await page.waitForFunction(() => {
    const select = document.querySelector("#playerQuality");
    return select && !select.disabled &&
      [...select.options].filter(option => option.value !== "auto").length >= 2;
  }, { timeout: 30000 });

  const options = await quality.locator("option").evaluateAll(items =>
    items.map(option => ({ value: option.value, label: option.textContent }))
  );
  const manualOptions = options.filter(option => option.value !== "auto");

  assert(manualOptions.length >= 2, "The player did not expose multiple manual qualities.");

  console.log("PASS: Browser HLS.js player parsed the manifest and populated quality levels.");

  const player = page.locator("#katzVideoPlayer");
  await player.waitFor({ state: "visible" });

  const playError = await player.evaluate(async element => {
    try {
      await element.play();
      return null;
    } catch (error) {
      return error.message;
    }
  });

  if (playError) {
    console.log("Playback start notice:", playError);
  }

  await page.waitForFunction(() => {
    const element = document.querySelector("#katzVideoPlayer");
    return element && element.currentTime > 0.25;
  }, { timeout: 20000 });

  console.log("PASS: Browser video playback advanced beyond the start.");

  const chosen = manualOptions[0];
  const height = chosen.label.match(/(\d+)p/)?.[1];

  await quality.selectOption(chosen.value);

  await page.waitForFunction(expectedHeight => {
    const label = document.querySelector("#playerRequestedQuality")?.textContent || "";
    return label.includes("Requested: " + expectedHeight + "p");
  }, height, { timeout: 5000 });

  console.log(`PASS: Manual quality selection requested ${height}p.`);

  await quality.selectOption("auto");
  await page.waitForFunction(() =>
    (document.querySelector("#playerRequestedQuality")?.textContent || "")
      .includes("Requested: Auto")
  );

  console.log("PASS: Player returned to automatic adaptive quality.");

  const failedHls = hlsResponses.filter(item => item.status >= 400);
  assert(
    failedHls.length === 0,
    `Browser HLS requests failed: ${JSON.stringify(failedHls)}`
  );

  assert(
    hlsResponses.some(item => item.url.includes("/segments/")),
    "Browser did not request any HLS media segments."
  );

  console.log("PASS: Browser loaded HLS media segments without HTTP errors.");
}

try {
  console.log("Starting isolated HLS playback regression test...");
  console.log("Temporary account:", username);

  await ensureFrontend();

  const health = await fetch(`${API}/health`);
  assert(health.ok, "Rust API is not healthy.");

  browser = await chromium.launch({ headless: true });
  context = await browser.newContext();
  const page = await context.newPage();

  page.on("pageerror", error => {
    console.error("Browser JavaScript error:", error.message);
  });

  await registerAndSignIn(page);
  await uploadFixture();

  const video = await waitForProcessedVideo();

  await verifyPrivateEndpoints();
  await verifyManifestsAndSegments();
  await page.reload({ waitUntil: "domcontentloaded" });

  await page.waitForFunction(
    () => document.querySelector("#accountButton")?.textContent?.trim().startsWith("@"),
    { timeout: 15000 }
  );

  await verifyBrowserPlayer(page, video);

  if (uploadedVideoId) {
    const removed = await context.request.delete(
      `${API}/v1/videos/${uploadedVideoId}`,
      { headers: { Origin: new URL(WEB).origin } }
    );
    assert(removed.ok(), "Owner could not remove the temporary test video.");
    console.log("PASS: Owner-only video removal endpoint accepted the test video.");
  }

  console.log("\nALL HLS PLAYBACK REGRESSION CHECKS PASSED.");

} catch (error) {
  console.error("\nHLS TEST FAILED:", error.message);
  process.exitCode = 1;

} finally {
  if (anonymousContext) await anonymousContext.close();
  if (context) await context.close();
  if (browser) await browser.close();
  if (webServer) webServer.kill();

  try {
    execFileSync(
      "python3",
      ["tests/cleanup-hls-test.py", username],
      { stdio: "inherit" }
    );
  } catch (error) {
    console.error("WARNING: HLS test cleanup failed:", error.message);
    process.exitCode = 1;
  }
}
