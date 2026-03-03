import { Dialog as SheetPrimitive } from 'bits-ui';
import Content from './sheet-content.svelte';
import Root from './sheet.svelte';

const Trigger = SheetPrimitive.Trigger;
const Close = SheetPrimitive.Close;
const Title = SheetPrimitive.Title;
const Description = SheetPrimitive.Description;

export {
  Root,
  Content,
  Trigger,
  Close,
  Title,
  Description,
  //
  Root as Sheet,
  Content as SheetContent,
  Trigger as SheetTrigger,
  Close as SheetClose,
  Title as SheetTitle,
  Description as SheetDescription,
};
