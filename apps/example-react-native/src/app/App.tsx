import { StatusBar } from 'expo-status-bar';
import { useMemo, useState } from 'react';
import { SafeAreaView } from 'react-native';
import { InteractiveEditorShell } from '../components/native/InteractiveEditorShell';
import { JsiRequiredFallback } from '../components/native/JsiRequiredFallback';
import { tallyDarkTheme, tallyLightTheme } from '../extensions/native';
import { ensureNativeJsiInstalled } from '../utils/nativeJsi';

export default function App() {
  const [dark, setDark] = useState(false);
  const jsiStatus = useMemo(() => ensureNativeJsiInstalled(), []);
  const theme = dark ? tallyDarkTheme : tallyLightTheme;

  return (
    <SafeAreaView style={{ flex: 1, backgroundColor: theme.colors.background }}>
      <StatusBar style={dark ? 'light' : 'dark'} />
      {jsiStatus.installed ? (
        <InteractiveEditorShell dark={dark} onToggleDark={() => setDark((d) => !d)} />
      ) : (
        <JsiRequiredFallback detail={jsiStatus.detail} theme={theme} />
      )}
    </SafeAreaView>
  );
}
