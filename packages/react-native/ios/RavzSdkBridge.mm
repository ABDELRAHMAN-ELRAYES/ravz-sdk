#if defined(__APPLE__) && __has_include(<React/RCTBridgeModule.h>)
#import "RavzSdkBridge.h"
#import <React/RCTBridge+Private.h>
#import <ReactCommon/RCTTurboModule.h>
#import <jsi/jsi.h>
#include "TurboModuleSpec.h"

@implementation RavzSdkBridge

RCT_EXPORT_MODULE(RavzSdkModule)

RCT_EXPORT_BLOCKING_SYNCHRONOUS_METHOD(install)
{
  RCTBridge* bridge = [RCTBridge currentBridge];
  RCTCxxBridge* cxxBridge = (RCTCxxBridge*)bridge;
  if (cxxBridge == nil || cxxBridge.runtime == nullptr) {
    return @NO;
  }
  auto* runtime = reinterpret_cast<facebook::jsi::Runtime*>(cxxBridge.runtime);
  bool ok = ravz::RavzSdkTurboModuleSpec::install(*runtime);
  return @(ok);
}

@end
#endif
