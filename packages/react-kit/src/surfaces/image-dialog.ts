"use client";

/**
 * Image Insertion Dialog & Host `AssetAdapter` Contract (`@ravz/react-kit/src/surfaces/image-dialog.ts`, §10.6, ADR-K07).
 *
 * The image control is omitted from the toolbar whenever no `AssetAdapter` is supplied.
 */

import {
  createElement,
  useId,
  useState,
  type FormEvent,
  type ReactElement,
} from 'react';
import {
  commands,
  Dialog,
  DialogContent,
  DialogTitle,
  useCommands,
  useSurfaceGeometry,
  type AssetResolver,
} from '@ravz/react';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';

/** @public */
export interface PickedImageAsset {
  readonly assetId?: string | undefined;
  readonly uri?: string | undefined;
  readonly alt?: string | undefined;
  readonly width?: number | undefined;
  readonly height?: number | undefined;
}

/** @public */
export interface AssetAdapter {
  readonly pick: () => Promise<PickedImageAsset | null>;
  readonly resolve?: AssetResolver | undefined;
}

/** @public */
export interface ImageDialogProps {
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  readonly assets: AssetAdapter | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function ImageDialog(props: ImageDialogProps): ReactElement | null {
  const { open, onOpenChange, assets, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const { dispatch } = useCommands();
  const geometry = useSurfaceGeometry();

  const [picked, setPicked] = useState<PickedImageAsset | null>(null);
  const [altText, setAltText] = useState('');
  const [busy, setBusy] = useState(false);
  const [pickError, setPickError] = useState<string | null>(null);
  const altId = useId();

  if (!assets || !open) return null;

  const closeAndReturnFocus = (): void => {
    setPicked(null);
    setAltText('');
    setPickError(null);
    onOpenChange(false);
    geometry.getSurfaceElement()?.focus({ preventScroll: true });
  };

  const handlePick = async (): Promise<void> => {
    setBusy(true);
    setPickError(null);
    try {
      const result = await assets.pick();
      if (result) {
        setPicked(result);
        setAltText(result.alt ?? '');
      }
    } catch (err) {
      setPickError(err instanceof Error ? err.message : themeCtx.messages['image.pickError']);
    } finally {
      setBusy(false);
    }
  };

  const handleInsert = (ev: FormEvent): void => {
    ev.preventDefault();
    if (!picked) return;
    const properties: Record<string, unknown> = {
      alt: altText,
      ...(picked.assetId ? { asset_id: picked.assetId } : {}),
      ...(picked.uri ? { uri: picked.uri } : {}),
      ...(picked.width ? { width: picked.width } : {}),
      ...(picked.height ? { height: picked.height } : {}),
    };
    dispatch(commands.insertBlockAfter('core.image', properties));
    closeAndReturnFocus();
  };

  return createElement(
    Dialog,
    { open, onOpenChange },
    createElement(
      DialogContent,
      {
        portalContainer: portalContainer ?? themeCtx.portalContainer,
        className: classNames?.['image-dialog'],
        'data-ravz-part': 'image-dialog',
      },
      createElement(DialogTitle, null, themeCtx.messages['image.dialogTitle']),
      createElement(
        'form',
        { onSubmit: handleInsert },
        createElement(
          'button',
          {
            type: 'button',
            disabled: busy,
            'data-ravz-part': 'toolbar-button',
            onClick: () => {
              void handlePick();
            },
          },
          busy ? themeCtx.messages['image.picking'] : themeCtx.messages['image.pickButton'],
        ),
        pickError
          ? createElement('div', { role: 'alert', 'data-ravz-part': 'error' }, pickError)
          : null,
        createElement('label', { htmlFor: altId }, themeCtx.messages['image.altLabel']),
        createElement('input', {
          id: altId,
          type: 'text',
          value: altText,
          placeholder: themeCtx.messages['image.altPlaceholder'],
          onChange: (ev: { target: { value: string } }) => setAltText(ev.target.value),
        }),
        createElement(
          'div',
          { 'data-ravz-part': 'toolbar-group' },
          createElement(
            'button',
            {
              type: 'submit',
              disabled: !picked || busy,
              'data-ravz-button-variant': 'primary',
            },
            themeCtx.messages['image.insert'],
          ),
          createElement(
            'button',
            {
              type: 'button',
              'data-ravz-part': 'toolbar-button',
              onClick: closeAndReturnFocus,
            },
            themeCtx.messages['image.cancel'],
          ),
        ),
      ),
    ),
  );
}
ImageDialog.displayName = 'ImageDialog';
