// Launch the supplied bundle through Finder's LaunchServices path and observe
// the window and authenticated WebView startup of that specific instance.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <dispatch/dispatch.h>
#include <stdio.h>

static NSString *canonicalPath(NSURL *url) {
    return url.URLByResolvingSymlinksInPath.URLByStandardizingPath.path;
}

static CGRect applicationWindow(pid_t pid) {
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    // CoreGraphics exposes owner, layer and bounds without requiring screen
    // recording or Accessibility permission. Window titles can be redacted.
    for (NSDictionary *window in windows) {
        if ([window[(__bridge NSString *)kCGWindowOwnerPID] intValue] != pid ||
            [window[(__bridge NSString *)kCGWindowLayer] intValue] != 0 ||
            [window[(__bridge NSString *)kCGWindowAlpha] doubleValue] <= 0) {
            continue;
        }
        CGRect bounds;
        if (CGRectMakeWithDictionaryRepresentation(
                (__bridge CFDictionaryRef)window[(__bridge NSString *)kCGWindowBounds], &bounds)
            && bounds.size.width >= 600 && bounds.size.height >= 300) {
            return bounds;
        }
    }
    return CGRectNull;
}

// NSRunningApplication state changes are delivered to the main run loop.
static void pollRunLoop(void) {
    [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.25]];
}

static int checkApplication(NSURL *url, NSString *identifier, NSString *home, NSString *logPath) {
    NSWorkspaceOpenConfiguration *configuration = [NSWorkspaceOpenConfiguration configuration];
    configuration.createsNewApplicationInstance = YES;
    configuration.promptsUserIfNeeded = NO;
    configuration.addsToRecentItems = NO;
    configuration.environment = @{@"HOME": home, @"PATH": @"/usr/bin:/bin:/usr/sbin:/sbin"};

    __block BOOL completed = NO;
    __block NSRunningApplication *app = nil;
    __block NSError *launchError = nil;
    [NSWorkspace.sharedWorkspace openApplicationAtURL:url configuration:configuration
        completionHandler:^(NSRunningApplication *instance, NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{
                app = instance;
                launchError = error;
                completed = YES;
            });
        }];
    NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + 30;
    while (!completed && NSProcessInfo.processInfo.systemUptime < deadline) {
        pollRunLoop();
    }
    if (!app) {
        fprintf(stderr, "LaunchServices failed: %s\n",
                launchError.localizedDescription.UTF8String ?: "no launch response in 30 s");
        return 1;
    }
    NSURL *executable = [url URLByAppendingPathComponent:@"Contents/MacOS/onetagger"];
    if (![app.bundleIdentifier isEqualToString:identifier] ||
        ![canonicalPath(app.bundleURL) isEqualToString:canonicalPath(url)] ||
        ![canonicalPath(app.executableURL) isEqualToString:canonicalPath(executable)]) {
        fprintf(stderr, "LaunchServices returned an unexpected application: %s (%s)\n",
                app.bundleURL.path.UTF8String ?: "(no path)", app.bundleIdentifier.UTF8String ?: "(no ID)");
        return 1;
    }

    pid_t pid = app.processIdentifier;
    CGRect window = CGRectNull;
    BOOL uiInitialized = NO;
    deadline = NSProcessInfo.processInfo.systemUptime + 60;
    while (!app.terminated && NSProcessInfo.processInfo.systemUptime < deadline) {
        @autoreleasepool {
            window = applicationWindow(pid);
            NSString *log = [NSString stringWithContentsOfFile:logPath encoding:NSUTF8StringEncoding error:NULL];
            uiInitialized = [log containsString:@"[INFO] onetagger_ui::socket: UI session initialized"];
        }
        if (uiInitialized && !CGRectIsNull(window)) break;
        pollRunLoop();
    }
    BOOL passed = !app.terminated && !CGRectIsNull(window) && uiInitialized;
    if (passed) {
        printf("LaunchServices opened %s (pid %d), onscreen window %.0f x %.0f, authenticated UI initialized\n",
               app.bundleURL.path.UTF8String, pid, window.size.width, window.size.height);
    } else {
        fprintf(stderr, "Finder smoke failed (pid %d, exited=%d, visible window=%d, UI initialized=%d)\n",
                pid, app.terminated, !CGRectIsNull(window), uiInitialized);
    }
    if (!app.terminated) {
        // Force-quit only the instance returned by LaunchServices. Its empty
        // temporary profile has no work to save. This needs no quit Apple event.
        [app forceTerminate];
        deadline = NSProcessInfo.processInfo.systemUptime + 5;
        while (!app.terminated && NSProcessInfo.processInfo.systemUptime < deadline) pollRunLoop();
    }
    if (!app.terminated) {
        fprintf(stderr, "Smoke instance %d did not exit\n", pid);
        return 1;
    }
    return passed ? 0 : 1;
}

int main(int argc, char *argv[]) {
    @autoreleasepool {
        if (argc != 5) {
            fprintf(stderr, "Usage: macos_window APP BUNDLE_IDENTIFIER TEMPORARY_HOME APPLICATION_LOG\n");
            return 2;
        }
        NSURL *url = [NSURL fileURLWithPath:@(argv[1]) isDirectory:YES];
        return checkApplication(url, @(argv[2]), @(argv[3]), @(argv[4]));
    }
}
