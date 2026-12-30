import { chromium } from "playwright";
import { createHmac } from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";

const WEB = "http://127.0.0.1:5173";
const API = "http://127.0.0.1:3000";
const LOCAL_MAIL = ".local-mail";
const suffix = Date.now().toString();
const username = `kbtest${suffix}`;
const email = `${username}@example.test`;
const password = "KatzBoxBrowserTest!2026";
const message = `Katz-box authenticated browser test ${suffix}`;
const followerUsername = `kbtest${Number(suffix) + 1}`;
const followerEmail = `${followerUsername}@example.test`;
const followerPassword = "KatzBoxFollowerTest!2026";



let browser;
let webServer;
let followerContext;

async function browserApi(page, path, method = "GET", data = undefined) {
    return page.evaluate(async ({ api, path, method, data }) => {
        const options = {
            method,
            credentials: "include",
            headers: { "Accept": "application/json" }
        };
        if (data !== undefined) {
            options.headers["Content-Type"] = "application/json";
            options.body = JSON.stringify(data);
        }
        const response = await fetch(api + path, options);
        const raw = await response.text();
        let payload = {};
        try { payload = raw ? JSON.parse(raw) : {}; } catch {}
        return { status: response.status, ok: response.ok, data: payload };
    }, { api: API, path, method, data });
}


function decodeBase32(secret) {
    const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let bits = 0;
    let value = 0;
    const bytes = [];

    for (const char of secret.replace(/=+$/g, "").toUpperCase()) {
        const digit = alphabet.indexOf(char);
        if (digit < 0) throw new Error("Invalid Base32 authenticator secret.");
        value = (value << 5) | digit;
        bits += 5;
        if (bits >= 8) {
            bytes.push((value >>> (bits - 8)) & 255);
            bits -= 8;
            value &= (1 << bits) - 1;
        }
    }

    return Buffer.from(bytes);
}

function totpCodeFromSecret(secret, time = Date.now()) {
    const counter = BigInt(Math.floor(time / 30000));
    const message = Buffer.alloc(8);
    message.writeBigUInt64BE(counter);

    const digest = createHmac("sha1", decodeBase32(secret))
        .update(message)
        .digest();

    const offset = digest[digest.length - 1] & 0x0f;
    const binary = (
        ((digest[offset] & 0x7f) << 24) |
        ((digest[offset + 1] & 0xff) << 16) |
        ((digest[offset + 2] & 0xff) << 8) |
        (digest[offset + 3] & 0xff)
    ) >>> 0;

    return String(binary % 1000000).padStart(6, "0");
}

async function assertPageFitsViewport(page, width) {
    const metrics = await page.evaluate(() => ({
        viewport: document.documentElement.clientWidth,
        document: Math.max(
            document.documentElement.scrollWidth,
            document.body.scrollWidth
        )
    }));

    if (metrics.document > metrics.viewport + 1) {
        throw new Error(
            `Horizontal page overflow at ${width}px: ` +
            `document ${metrics.document}px, viewport ${metrics.viewport}px.`
        );
    }

    console.log(`PASS: Page fits ${width}px viewport.`);
}

async function assertModalFitsViewport(page, width, label) {
    const metrics = await page.locator("#modalContent").evaluate(element => {
        const rect = element.getBoundingClientRect();
        const controls = [...element.querySelectorAll("input, button")].map(item => {
            const box = item.getBoundingClientRect();
            return { left: box.left, right: box.right };
        });

        return {
            left: rect.left,
            right: rect.right,
            scrollWidth: element.scrollWidth,
            clientWidth: element.clientWidth,
            controls
        };
    });

    if (
        metrics.left < -1 ||
        metrics.right > width + 1 ||
        metrics.scrollWidth > metrics.clientWidth + 2 ||
        metrics.controls.some(item => item.left < -1 || item.right > width + 1)
    ) {
        throw new Error(`The ${label} modal does not fit the ${width}px viewport.`);
    }

    console.log(`PASS: ${label} modal fits ${width}px viewport.`);
}

async function waitForVerificationToken(targetEmail) {
    const deadline = Date.now() + 30000;

    while (Date.now() < deadline) {
        try {
            const message = await readFile(LOCAL_MAIL, "utf8");
            const match = message.match(/[?&]verify=([A-Za-z0-9_-]+)/);
            if (match) return match[1];
        } catch (error) {
            if (error.code !== "ENOENT") throw error;
        }

        await new Promise(resolve => setTimeout(resolve, 300));
    }

    throw new Error("Verification link was not written to .local-mail within 30 seconds.");
}

try {
    console.log("Starting browser test...");

    try {
        const response = await fetch(WEB);
        if (!response.ok) throw new Error("Frontend server returned HTTP " + response.status);
    } catch {
        console.log("Starting frontend server automatically...");
        webServer = spawn("python3", [
            "-m", "http.server", "5173", "--bind", "127.0.0.1"
        ], {
            cwd: "apps/web",
            stdio: "ignore"
        });

        let ready = false;
        for (let i = 0; i < 30; i++) {
            await new Promise(resolve => setTimeout(resolve, 500));
            try {
                const response = await fetch(WEB);
                if (response.ok) {
                    ready = true;
                    break;
                }
            } catch {}
        }
        if (!ready) throw new Error("Could not start frontend server.");
    }

    const health = await fetch(`${API}/health`);
    if (!health.ok) throw new Error("Rust API is not healthy.");

    browser = await chromium.launch({ headless: true });
    const page = await browser.newPage();

    page.on("pageerror", error => {
        console.error("Browser JavaScript error:", error.message);
    });

    console.log("Opening Katz-box...");
    await page.goto(WEB, { waitUntil: "domcontentloaded" });

    await page.locator("#composeText").waitFor({ state: "visible", timeout: 10000 });

    console.log("Checking automated responsive viewport layouts...");
    for (const width of [320, 360, 390, 768, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        await page.waitForTimeout(100);
        await assertPageFitsViewport(page, width);
    }
    await page.setViewportSize({ width: 1280, height: 900 });

    console.log("Opening account registration...");
    await page.locator("#accountButton").click();
    await page.locator("#authSwitch").click();

    console.log("Registering temporary browser-test account...");
    await page.locator("#authUsername").fill(username);
    await page.locator("#authEmail").fill(email);
    await page.locator("#authPassword").fill(password);
    await page.locator("#authSubmit").click();

    await page.locator("#authForm").waitFor({ state: "visible", timeout: 10000 });
    await page.waitForFunction(
        () => {
            const button = document.querySelector("#authSubmit")?.textContent || "";
            const error = document.querySelector("#authError")?.textContent?.trim() || "";
            return button.includes("Sign in") || error.length > 0;
        },
        { timeout: 15000 }
    );

    const registrationError = await page.locator("#authError").textContent();
    if (registrationError?.trim()) {
        throw new Error("Registration rejected: " + registrationError.trim());
    }

    console.log("Checking unverified login is blocked...");
    const blockedLogin = await page.evaluate(async ({ email, password }) => {
        const response = await fetch("http://127.0.0.1:3000/v1/auth/login", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ email, password })
        });
        return response.status;
    }, { email, password });
    if (blockedLogin !== 403) {
        throw new Error(`Expected unverified login HTTP 403; received ${blockedLogin}.`);
    }
    console.log("PASS: Unverified login rejected.");

    console.log("Waiting for the verification email in the local development mailbox...");
    const verificationToken = await waitForVerificationToken(email);

    console.log("Opening verification link...");
    await page.goto(`${WEB}/?verify=${encodeURIComponent(verificationToken)}`, {
        waitUntil: "domcontentloaded"
    });
    await page.getByText("Email verified", { exact: true }).waitFor({ timeout: 15000 });
    console.log("PASS: Browser email verification completed.");

    await page.locator("#verifiedSignIn").click();
    await page.locator("#authEmail").fill(email);
    await page.locator("#authPassword").fill(password);
    await page.locator("#authSubmit").click();

    await page.waitForFunction(
        () => {
            const account = document.querySelector("#accountButton")?.textContent?.trim() || "";
            const error = document.querySelector("#authError")?.textContent?.trim() || "";
            return account.startsWith("@") || error.length > 0;
        },
        { timeout: 15000 }
    );

    const accountLabel = await page.locator("#accountButton").textContent();
    if (!accountLabel?.trim().startsWith("@")) {
        const loginError = await page.locator("#authError").textContent().catch(() => "");
        throw new Error("Browser sign-in was rejected: " + (loginError?.trim() || "No error message was displayed."));
    }
    console.log("PASS: Verified account signed in through the browser.");

    console.log("Checking persistent sign-in after refresh...");
    await page.reload({ waitUntil: "domcontentloaded" });

    await page.waitForFunction(
        () => document.querySelector("#accountButton")?.textContent?.trim().startsWith("@"),
        { timeout: 15000 }
    );
    console.log("PASS: Session survived page refresh.");

    const cookies = await page.context().cookies(API);
    const sessionCookie = cookies.find(cookie => cookie.name === "katzbox_session");

    if (!sessionCookie || !sessionCookie.httpOnly) {
        throw new Error("Session cookie missing or not HttpOnly.");
    }
    console.log("PASS: Session cookie is HttpOnly.");


    console.log("\nTesting authenticator enrollment and recovery...");
    await page.locator("#accountButton").click();
    await page.locator("#manageAuthenticator").click();
    await page.locator("#totpSetupForm").waitFor({ state: "visible", timeout: 10000 });

    // Check that the account-security form stays inside a narrow mobile viewport.
    await page.setViewportSize({ width: 320, height: 900 });
    await assertModalFitsViewport(page, 320, "Authenticator setup");
    await page.setViewportSize({ width: 390, height: 844 });

    await page.locator("#totpSetupPassword").fill(password);
    await page.locator("#totpSetupSubmit").click();
    await page.locator("#totpConfirmForm").waitFor({ state: "visible", timeout: 10000 });

    const authenticatorSecret = (
        await page.locator(".totp-secret").textContent()
    )?.trim();

    if (!authenticatorSecret) {
        throw new Error("Authenticator setup did not display a secret.");
    }

    await page.locator("#totpConfirmCode").fill(
        totpCodeFromSecret(authenticatorSecret)
    );
    await page.locator("#totpConfirmSubmit").click();
    await page.locator("#totpRecoveryDone").waitFor({
        state: "visible",
        timeout: 10000
    });

    const recoveryCodes = await page.locator(".totp-recovery-list code").allTextContents();
    if (recoveryCodes.length !== 10 || recoveryCodes.some(code => !code.trim())) {
        throw new Error(`Expected 10 recovery codes; received ${recoveryCodes.length}.`);
    }
    console.log("PASS: Authenticator enabled and ten recovery codes displayed once.");

    // Check recovery-code modal layout at phone-sized widths.
    await assertModalFitsViewport(page, 390, "Recovery codes");
    await page.setViewportSize({ width: 320, height: 900 });
    await assertModalFitsViewport(page, 320, "Recovery codes");
    await page.setViewportSize({ width: 1280, height: 900 });

    await page.locator("#totpRecoveryDone").click();
    await page.locator("#totpSettingsClose").waitFor({
        state: "visible",
        timeout: 10000
    });
    await page.locator("#totpSettingsClose").click();

    // Wait until the next TOTP period so a code used to confirm enrollment
    // cannot be mistaken for a replay during the first login.
    const nextPeriod = (Math.floor(Date.now() / 30000) + 1) * 30000 + 1200;
    if (nextPeriod > Date.now()) {
        await page.waitForTimeout(nextPeriod - Date.now());
    }

    console.log("Testing password plus authenticator-code login...");
    await page.locator("#accountButton").click();
    await page.locator("#signOut").click();
    await page.locator("#accountButton").click();
    await page.locator("#authEmail").fill(email);
    await page.locator("#authPassword").fill(password);
    await page.locator("#authSubmit").click();

    await page.locator("#totpLoginForm").waitFor({
        state: "visible",
        timeout: 10000
    });
    await page.setViewportSize({ width: 320, height: 900 });
    await assertModalFitsViewport(page, 320, "Two-step login");
    await page.setViewportSize({ width: 1280, height: 900 });

    await page.locator("#totpLoginCode").fill(
        totpCodeFromSecret(authenticatorSecret)
    );
    await page.locator("#totpLoginSubmit").click();

    await page.waitForFunction(
        () => document.querySelector("#accountButton")?.textContent?.trim().startsWith("@"),
        { timeout: 15000 }
    );
    console.log("PASS: Two-step login accepted a valid authenticator code.");

    console.log("Testing one-time recovery-code login...");
    await page.locator("#accountButton").click();
    await page.locator("#signOut").click();
    await page.locator("#accountButton").click();
    await page.locator("#authEmail").fill(email);
    await page.locator("#authPassword").fill(password);
    await page.locator("#authSubmit").click();

    await page.locator("#totpLoginForm").waitFor({
        state: "visible",
        timeout: 10000
    });
    await page.locator("#totpLoginCode").fill(recoveryCodes[0].trim());
    await page.locator("#totpLoginSubmit").click();

    await page.waitForFunction(
        () => document.querySelector("#accountButton")?.textContent?.trim().startsWith("@"),
        { timeout: 15000 }
    );
    console.log("PASS: One-time recovery code completed sign-in.");

    console.log("Testing password-confirmed authenticator disable...");
    await page.locator("#accountButton").click();
    await page.locator("#manageAuthenticator").click();
    await page.locator("#totpDisableForm").waitFor({
        state: "visible",
        timeout: 10000
    });

    const remainingBeforeDisable = await page.locator(".totp-status").innerText();
    if (!remainingBeforeDisable.includes("9 recovery codes")) {
        throw new Error("Recovery-code login did not consume exactly one recovery code.");
    }

    await page.locator("#totpDisablePassword").fill(password);
    await page.locator("#totpDisableCode").fill(recoveryCodes[1].trim());
    await page.locator("#totpDisableSubmit").click();

    await page.waitForFunction(
        () => document.querySelector(".totp-status strong")?.textContent?.trim() === "Not enabled",
        { timeout: 15000 }
    );
    console.log("PASS: Authenticator disabled with password and a second recovery code.");

    // Leave the test account signed in, with authenticator disabled, for the
    // existing post, notification, and logout tests below.
    await page.locator("#totpSettingsClose").click();
    await page.setViewportSize({ width: 1280, height: 900 });


    console.log("Writing authenticated test post...");
    await page.locator("#composeText").fill(message);
    await page.locator("#publish").click();

    console.log("Checking Rust API for the new post...");

    let found = false;
    const deadline = Date.now() + 15000;

    while (Date.now() < deadline) {
        const response = await fetch(`${API}/v1/posts`);
        if (!response.ok) {
            throw new Error(`Posts API returned HTTP ${response.status}`);
        }

        const posts = await response.json();
        if (posts.some(post =>
            post.text === message &&
            post.handle === `@${username}`
        )) {
            found = true;
            break;
        }

        await new Promise(resolve => setTimeout(resolve, 500));
    }

    if (!found) {
        throw new Error("The authenticated post did not reach the Rust API within 15 seconds.");
    }

    console.log("\nPASS: Browser registered an account and published an authenticated post!");
    console.log("PASS: The API attributed the post to the signed-in account.");

    console.log("\nTesting browser notifications with a second account...");
    followerContext = await browser.newContext();
    const followerPage = await followerContext.newPage();
    await followerPage.goto(WEB, { waitUntil: "domcontentloaded" });

    console.log("Registering the temporary follower account...");
    const followerRegistration = await browserApi(
        followerPage,
        "/v1/auth/register",
        "POST",
        {
            username: followerUsername,
            email: followerEmail,
            password: followerPassword
        }
    );
    if (!followerRegistration.ok) {
        throw new Error(
            `Follower registration failed: HTTP ${followerRegistration.status} ` +
            JSON.stringify(followerRegistration.data)
        );
    }

    console.log("Verifying the follower account...");
    const followerToken = await waitForVerificationToken(followerEmail);
    const followerVerification = await browserApi(
        followerPage,
        "/v1/auth/verify-email",
        "POST",
        { token: followerToken }
    );
    if (!followerVerification.ok) {
        throw new Error("Follower email verification failed.");
    }

    const followerLogin = await browserApi(
        followerPage,
        "/v1/auth/login",
        "POST",
        { email: followerEmail, password: followerPassword }
    );
    if (!followerLogin.ok) {
        throw new Error(
            `Follower sign-in failed: HTTP ${followerLogin.status}`
        );
    }

    console.log("Second account following the browser-test account...");
    const followResult = await browserApi(
        followerPage,
        `/v1/profiles/${encodeURIComponent(username)}/follow`,
        "POST",
        {}
    );
    if (!followResult.ok) {
        throw new Error(
            `Follow request failed: HTTP ${followResult.status} ` +
            JSON.stringify(followResult.data)
        );
    }
    console.log("PASS: Second account successfully followed the first.");

    const publishedPostsResponse = await fetch(`${API}/v1/posts`);
    if (!publishedPostsResponse.ok) {
        throw new Error("Could not retrieve the published browser-test post.");
    }
    const publishedPosts = await publishedPostsResponse.json();
    const publishedPost = publishedPosts.find(post =>
        post.text === message && post.handle === `@${username}`
    );
    if (!publishedPost) {
        throw new Error("Could not identify the browser-test post for notification testing.");
    }

    const likeResult = await browserApi(
        followerPage,
        `/v1/posts/${publishedPost.id}/like`,
        "POST",
        {}
    );
    if (!likeResult.ok) {
        throw new Error(
            `Like request failed: HTTP ${likeResult.status} ` +
            JSON.stringify(likeResult.data)
        );
    }
    console.log("PASS: Second account liked the first account's post.");

    console.log("Checking the first account's unread notification badge...");
    await page.reload({ waitUntil: "domcontentloaded" });
    await page.waitForFunction(
        () => {
            const badge = document.querySelector("#notificationCount");
            return badge && !badge.hidden && badge.textContent.trim() === "2";
        },
        { timeout: 15000 }
    );
    console.log("PASS: Unread notification badge displays 2.");

    console.log("Opening the notification panel...");
    await page.locator("#notificationsButton").click();
    await page.getByRole("heading", {
        name: "Notifications",
        exact: true
    }).waitFor({ timeout: 10000 });

    const notificationItems = page.locator(".notification-item");
    await notificationItems.first().waitFor({
        state: "visible",
        timeout: 10000
    });

    if (await notificationItems.count() !== 2) {
        throw new Error("Expected one like and one follow notification.");
    }

    const notificationText = await notificationItems.first().innerText();
    if (
        !notificationText.includes(followerUsername) ||
        !notificationText.includes("liked your post")
    ) {
        throw new Error(
            "The newest notification did not identify the post's liker."
        );
    }
    console.log("PASS: Notification panel displays the like notification.");

    console.log("Opening the post from its notification...");
    await page.locator("[data-notification-post]").first().click();

    const postTarget = page.locator(`#post${publishedPost.id}`);
    await postTarget.waitFor({ state: "visible", timeout: 10000 });

    const openedPostText = await postTarget.innerText();
    if (!openedPostText.includes(message)) {
        throw new Error("Notification opened a post with unexpected content.");
    }
    console.log("PASS: Like notification opened the exact original post.");

    console.log("Reopening notifications to mark them as read...");
    await page.locator("#notificationsButton").click();
    await page.getByRole("heading", {
        name: "Notifications",
        exact: true
    }).waitFor({ timeout: 10000 });

    const markReadButton = page.locator("#markNotificationsRead");
    await markReadButton.waitFor({
        state: "visible",
        timeout: 10000
    });
    await markReadButton.click();

    await page.waitForFunction(
        () => document.querySelector("#notificationCount")?.hidden === true,
        { timeout: 10000 }
    );
    console.log("PASS: Explicit mark-as-read action clears the unread badge.");

    const readState = await browserApi(page, "/v1/notifications");
    if (!readState.ok || Number(readState.data.unread_count) !== 0) {
        throw new Error("Notification read state was not cleared by the panel.");
    }
    console.log("PASS: API confirms zero unread notifications.");

    console.log("Testing comment and reply notifications...");

    const commentBody = `Browser-test comment ${Date.now()}`;
    const rootBody = `Browser-test parent comment ${Date.now()}`;
    const replyBody = `Browser-test reply ${Date.now()}`;

    // A follower's top-level comment should notify the post author.
    const commentResult = await browserApi(
        followerPage,
        `/v1/posts/${publishedPost.id}/comments`,
        "POST",
        { body: commentBody }
    );
    if (!commentResult.ok || !commentResult.data.id) {
        throw new Error(
            "Could not create test comment: " +
            JSON.stringify(commentResult.data)
        );
    }
    const followerCommentId = Number(commentResult.data.id);
    console.log("PASS: Follower created a top-level comment.");

    // The post author creates the parent comment.
    const rootResult = await browserApi(
        page,
        `/v1/posts/${publishedPost.id}/comments`,
        "POST",
        { body: rootBody }
    );
    if (!rootResult.ok || !rootResult.data.id) {
        throw new Error(
            "Could not create parent comment: " +
            JSON.stringify(rootResult.data)
        );
    }
    const rootCommentId = Number(rootResult.data.id);

    // The follower replies to the author's comment.
    const replyResult = await browserApi(
        followerPage,
        `/v1/posts/${publishedPost.id}/comments`,
        "POST",
        { body: replyBody, parent_id: rootCommentId }
    );
    if (!replyResult.ok || !replyResult.data.id) {
        throw new Error(
            "Could not create test reply: " +
            JSON.stringify(replyResult.data)
        );
    }
    const replyId = Number(replyResult.data.id);
    console.log("PASS: Follower replied to the author's comment.");

    await page.reload({ waitUntil: "domcontentloaded" });

    await page.waitForFunction(
        () => {
            const badge = document.querySelector("#notificationCount");
            return badge && !badge.hidden && badge.textContent.trim() === "2";
        },
        { timeout: 15000 }
    );
    console.log("PASS: Comment and reply generated two unread notifications.");

    // Test the newest notification: the reply.
    await page.locator("#notificationsButton").click();
    await page.getByRole("heading", {
        name: "Notifications",
        exact: true
    }).waitFor({ timeout: 10000 });

    const replyNotification = page.locator(".notification-item").filter({
        hasText: "replied to your comment"
    }).first();

    await replyNotification.waitFor({ state: "visible", timeout: 10000 });
    const replyButton = replyNotification.locator("[data-notification-post]");
    console.log("Reply notification post ID:", await replyButton.getAttribute("data-notification-post"));
    console.log("Reply notification comment ID:", await replyButton.getAttribute("data-notification-comment"));
    console.log("Expected reply ID:", replyId);

    const singlePostDiagnostic = await browserApi(
        page,
        `/v1/posts/${publishedPost.id}`
    );
    console.log("Single-post endpoint status:", singlePostDiagnostic.status);
    console.log("Single-post endpoint body:", JSON.stringify(singlePostDiagnostic.data));

    await replyButton.click();

    await page.getByRole("heading", {
        name: "Conversation",
        exact: true
    }).waitFor({ state: "visible", timeout: 10000 }).catch(() => {});

    console.log("Conversation modal content:", await page.locator("#modalContent").innerText());

    const commentsDiagnostic = await browserApi(
        page,
        `/v1/posts/${publishedPost.id}/comments`
    );
    console.log("Comments API response:", JSON.stringify(commentsDiagnostic.data));

    const replyTarget = page.locator(`#comment${replyId}`);
    await replyTarget.waitFor({ state: "visible", timeout: 10000 });

    if (!(await replyTarget.innerText()).includes(replyBody)) {
        throw new Error("Reply notification opened the wrong comment.");
    }
    await page.waitForFunction(
        id => document.getElementById(`comment${id}`)?.classList.contains(
            "notification-comment-target"
        ),
        replyId,
        { timeout: 5000 }
    );
    console.log("PASS: Reply notification opened and highlighted the exact reply.");

    // Close the conversation and test the top-level comment notification.
    await page.locator("#closeComments").click();
    await page.locator("#notificationsButton").click();

    const commentNotification = page.locator(".notification-item").filter({
        hasText: "commented on your post"
    }).first();

    await commentNotification.waitFor({ state: "visible", timeout: 10000 });
    await commentNotification.locator("[data-notification-post]").click();

    const commentTarget = page.locator(`#comment${followerCommentId}`);
    await commentTarget.waitFor({ state: "visible", timeout: 10000 });

    if (!(await commentTarget.innerText()).includes(commentBody)) {
        throw new Error("Comment notification opened the wrong comment.");
    }
    await page.waitForFunction(
        id => document.getElementById(`comment${id}`)?.classList.contains(
            "notification-comment-target"
        ),
        followerCommentId,
        { timeout: 5000 }
    );
    console.log("PASS: Comment notification opened and highlighted the exact comment.");

    await page.locator("#closeComments").click();
    console.log("PASS: Comment and reply notification tests completed.");

    await followerContext.close();
    followerContext = undefined;
    console.log("PASS: Notification browser test completed.");

    console.log("\\nTesting logout and session revocation...");

    // Dismiss any modal left open by the notification navigation flow.
    const modalClose = page.locator("#modal .modal-close");
    if (await modalClose.isVisible().catch(() => false)) {
        await modalClose.click({ force: true });
    }

    await page.locator("#modal.show").waitFor({
        state: "hidden",
        timeout: 5000
    }).catch(async () => {
        await page.keyboard.press("Escape");
        await page.locator("#modal.show").waitFor({
            state: "hidden",
            timeout: 5000
        });
    });

    await page.locator("#accountButton").click();
    await page.locator("#signOut").click();

    await page.waitForFunction(
        () => document.querySelector("#accountButton")?.textContent?.trim() === "Sign in",
        { timeout: 10000 }
    );
    console.log("PASS: Account signed out in the browser.");

    const cookiesAfterLogout = await page.context().cookies(API);
    const remainingSession = cookiesAfterLogout.find(
        cookie => cookie.name === "katzbox_session"
    );

    if (remainingSession) {
        throw new Error("Session cookie remains after logout.");
    }
    console.log("PASS: Session cookie cleared.");

    await page.reload({ waitUntil: "domcontentloaded" });

    await page.waitForFunction(
        () => document.querySelector("#accountButton")?.textContent?.trim() === "Sign in",
        { timeout: 10000 }
    );
    console.log("PASS: Refresh did not restore the signed-out account.");

    const meStatus = await page.evaluate(async () => {
        const response = await fetch("http://127.0.0.1:3000/v1/auth/me", {
            credentials: "include",
            cache: "no-store"
        });
        return response.status;
    });

    if (meStatus !== 401) {
        throw new Error(`Expected /v1/auth/me to reject the revoked session with 401; received ${meStatus}.`);
    }
    console.log("PASS: Revoked session rejected after refresh.");

    console.log("Test username:", username);
    console.log("No passwords or access tokens were printed.");

} catch (error) {
    console.error("\nFAIL:", error.message);
    process.exitCode = 1;
} finally {
    if (followerContext) await followerContext.close();
    if (browser) await browser.close();
    if (webServer) webServer.kill();
    try {
        execFileSync(
            "python3",
            ["tests/cleanup-test-account.py", username, followerUsername],
            { stdio: "inherit" }
        );
    } catch {
        console.error("WARNING: Temporary browser-test account cleanup failed.");
        process.exitCode = 1;
    }
}
