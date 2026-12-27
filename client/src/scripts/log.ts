export interface LogEntry {
    time: string;
    level: string;
    module: string;
    line: string;
    count: number;
}

const header = /^(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}) \[(DEBUG|INFO|WARN|ERROR|TRACE)\] (\S+): (.*)$/;

// The Rust logger writes its startup banner as a continuation after a blank line.
function sessionStart(raw: string) {
    let end = raw.lastIndexOf('\nStarting OneTagger v');
    if (end < 0) return 0;
    while (end > 0 && (raw[end] === '\n' || raw[end] === '\r')) end--;
    const start = raw.lastIndexOf('\n', end) + 1;
    return header.test(raw.slice(start, end + 1)) ? start : 0;
}

export function parseLog(raw: string, full: boolean): LogEntry[] {
    const entries: LogEntry[] = [];
    let current: LogEntry | undefined;
    function finishEntry() {
        if (!current) return;
        const last = entries[entries.length - 1];
        if (last && last.line === current.line && last.level === current.level && last.module === current.module) {
            last.count++;
        } else {
            entries.push(current);
        }
    }

    const lines = raw.slice(full ? 0 : sessionStart(raw)).split(/\r?\n/);
    if (lines[lines.length - 1] === '') lines.pop();
    for (const line of lines) {
        const match = header.exec(line);
        if (match) {
            finishEntry();
            current = { time: match[1], level: match[2], module: match[3], line: match[4], count: 1 };
        } else if (current) {
            current.line += '\n' + line;
        }
    }
    finishEntry();
    return entries;
}
