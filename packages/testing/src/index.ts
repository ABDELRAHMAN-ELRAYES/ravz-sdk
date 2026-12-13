export {
  collectAriaTree,
  type AriaNodeSnapshot,
} from './a11y-helpers';
export {
  dispatchSyntheticCompositionSequence,
  type SimulatedCompositionReport,
} from './composition-sim';
export {
  extractCanonicalDomTree,
  isContractAttribute,
  scanDomForUnexpectedSinks,
  serializeCanonicalDom,
  type CanonicalDomNode,
} from './dom-serializer';
export {
  createFakeAssetResolver,
  createInMemoryDocumentStorage,
  type InMemoryStoragePort,
} from './fake-storage';
export {
  createResourceLedger,
  type ResourceCategory,
  type ResourceEntry,
  type ResourceLedger,
  type ResourceLedgerSnapshot,
} from './ledger';
