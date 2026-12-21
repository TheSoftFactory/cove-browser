// WKWebView owns registration, origin checks, assertions and key transport.
// This menu requests browser permission only, never credentials or site data.
#import <AppKit/AppKit.h>
#import <AuthenticationServices/ASAuthorizationWebBrowserPublicKeyCredentialManager.h>
#import <Security/SecTask.h>

typedef ASAuthorizationWebBrowserPublicKeyCredentialManagerAuthorizationState AccessState;

@interface CovePasskeyAccess : NSObject
@end

@implementation CovePasskeyAccess

+ (void)load {
    @autoreleasepool {
        [NSNotificationCenter.defaultCenter
            addObserver:self selector:@selector(install:)
            name:NSApplicationDidFinishLaunchingNotification object:nil];
    }
}

+ (void)install:(NSNotification *)note {
    NSMenu *app = NSApp.mainMenu.itemArray.firstObject.submenu;
    if (!app || [app itemWithTitle:@"Passkey Access…"]) return;
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:@"Passkey Access…"
        action:@selector(request:) keyEquivalent:@""];
    item.target = self;
    [app insertItem:item atIndex:MIN(2, app.numberOfItems)];
}

+ (BOOL)hasBrowserAccess {
    SecTaskRef task = SecTaskCreateFromSelf(NULL);
    if (!task) return NO;
    id value = CFBridgingRelease(SecTaskCopyValueForEntitlement(task,
        CFSTR("com.apple.developer.web-browser.public-key-credential"), NULL));
    CFRelease(task);
    return [value isEqual:@YES];
}

+ (void)explain:(NSString *)title details:(NSString *)details {
    NSAlert *alert = [NSAlert new];
    alert.messageText = title;
    alert.informativeText = details;
    [alert addButtonWithTitle:@"OK"];
    [alert runModal];
}

+ (void)report:(AccessState)state {
    if (state == ASAuthorizationWebBrowserPublicKeyCredentialManagerAuthorizationStateAuthorized) {
        [self explain:@"Passkey access is enabled"
              details:@"Return to the website and choose its passkey sign-in option. WebKit and macOS handle authentication. Security keys also depend on your device and the website."];
    } else if (state == ASAuthorizationWebBrowserPublicKeyCredentialManagerAuthorizationStateDenied) {
        [self explain:@"Passkey access is off"
              details:@"Check your browser passkey permissions in System Settings or choose another sign-in method on the website."];
    } else {
        [self explain:@"Access was not granted"
              details:@"Choose Passkey Access again when you are ready to grant permission."];
    }
}

+ (void)request:(id)sender {
    if (![self hasBrowserAccess]) {
        [self explain:@"Passkeys and security keys are limited in this build"
              details:@"This copy of Cove lacks Apple’s browser credential entitlement. For sites that require a passkey or security key, use another supported browser. If the site offers a different sign-in method, you can choose it in Cove."];
        return;
    }
    static ASAuthorizationWebBrowserPublicKeyCredentialManager *manager;
    static BOOL pending;
    if (!manager) manager = [ASAuthorizationWebBrowserPublicKeyCredentialManager new];
    if (pending) return;
    AccessState state = manager.authorizationStateForPlatformCredentials;
    if (state != ASAuthorizationWebBrowserPublicKeyCredentialManagerAuthorizationStateNotDetermined) {
        [self report:state];
        return;
    }
    pending = YES;
    [manager requestAuthorizationForPublicKeyCredentials:^(AccessState granted) {
        dispatch_async(dispatch_get_main_queue(), ^{
            pending = NO;
            [self report:granted];
        });
    }];
}

@end
