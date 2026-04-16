// Persistent Playwright browser helper.
// Communicates with Rust via JSON lines on stdin/stdout.
const { chromium } = require('playwright');

let browser = null;
let page = null;

function respond(id, data) {
    const line = JSON.stringify({ id, ...data }) + '\n';
    process.stdout.write(line);
}

// Process commands sequentially via a queue
const queue = [];
let processing = false;

async function processQueue() {
    if (processing) return;
    processing = true;
    while (queue.length > 0) {
        const cmd = queue.shift();
        await handleCommand(cmd);
    }
    processing = false;
}

async function handleCommand(cmd) {
    const { id, action } = cmd;
    try {
        if (action === 'launch') {
            browser = await chromium.launch({ headless: cmd.headless !== false });
            page = await browser.newPage({
                viewport: { width: cmd.width || 1280, height: cmd.height || 720 },
            });
            respond(id, { ok: true });

        } else if (action === 'goto') {
            await page.goto(cmd.url, { waitUntil: 'domcontentloaded', timeout: 15000 });
            await page.waitForTimeout(1500);
            const screenshot = await page.screenshot();
            respond(id, {
                ok: true,
                screenshot: screenshot.toString('base64'),
                url: page.url(),
                title: await page.title(),
            });

        } else if (action === 'screenshot') {
            const screenshot = await page.screenshot();
            respond(id, {
                ok: true,
                screenshot: screenshot.toString('base64'),
                url: page.url(),
                title: await page.title(),
            });

        } else if (action === 'click') {
            await page.mouse.click(cmd.x, cmd.y);
            await page.waitForTimeout(1500);
            const screenshot = await page.screenshot();
            respond(id, {
                ok: true,
                screenshot: screenshot.toString('base64'),
                url: page.url(),
                title: await page.title(),
            });

        } else if (action === 'type') {
            await page.mouse.click(cmd.x, cmd.y);
            await page.waitForTimeout(200);
            await page.keyboard.press('Control+a');
            await page.keyboard.type(cmd.text, { delay: 30 });
            await page.waitForTimeout(300);
            const screenshot = await page.screenshot();
            respond(id, {
                ok: true,
                screenshot: screenshot.toString('base64'),
                url: page.url(),
                title: await page.title(),
            });

        } else if (action === 'close') {
            if (browser) await browser.close();
            respond(id, { ok: true });
            process.exit(0);

        } else {
            respond(id, { ok: false, error: `Unknown action: ${action}` });
        }
    } catch (err) {
        respond(id, { ok: false, error: err.message });
    }
}

// Read stdin line by line
let buffer = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => {
    buffer += chunk;
    const lines = buffer.split('\n');
    buffer = lines.pop(); // keep incomplete line
    for (const line of lines) {
        if (line.trim()) {
            try {
                queue.push(JSON.parse(line));
                processQueue();
            } catch {}
        }
    }
});

process.stdin.on('end', async () => {
    if (browser) await browser.close();
    process.exit(0);
});
