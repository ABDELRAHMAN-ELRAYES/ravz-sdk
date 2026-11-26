#if defined(__APPLE__) && __has_include(<React/RCTBridgeModule.h>)
#import <React/RCTBridgeModule.h>

@interface RavzSdkBridge : NSObject <RCTBridgeModule>
@end
#endif
