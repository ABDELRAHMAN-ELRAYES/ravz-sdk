module.exports = {
  dependency: {
    platforms: {
      ios: {},
      android: {
        sourceDir: 'android',
        cmakeListsPath: 'CMakeLists.txt',
        packageImportPath: 'import com.ravzsdk.RavzSdkPackage;',
        packageInstance: 'new RavzSdkPackage()',
      },
    },
  },
};
