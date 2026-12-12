use std::path::Path;
use windows::core::BSTR;
use windows::Win32::Data::Xml::MsXml::{DOMDocument60, IXMLDOMDocument2};
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, VARIANT_FALSE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Variant::VARIANT;

const STYLESHEETS: [&str; 2] = [
    r"C:\Program Files\Microsoft Office 15\root\office15\OMML2MML.XSL",
    r"C:\Program Files\Microsoft Office\Office14\OMML2MML.XSL",
];

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // Balances an initialization on this same thread.
        unsafe { CoUninitialize() };
    }
}

fn document() -> windows::core::Result<IXMLDOMDocument2> {
    // Both DOMs are synchronous in-process objects on an initialized thread.
    unsafe {
        let doc =
            CoCreateInstance::<_, IXMLDOMDocument2>(&DOMDocument60, None, CLSCTX_INPROC_SERVER)?;
        doc.Setasync(VARIANT_FALSE)?;
        doc.SetvalidateOnParse(VARIANT_FALSE)?;
        doc.SetresolveExternals(VARIANT_FALSE)?;
        doc.setProperty(&BSTR::from("ProhibitDTD"), &VARIANT::from(true))?;
        Ok(doc)
    }
}

pub(super) fn transform(xml: String) -> Option<String> {
    let path = STYLESHEETS
        .into_iter()
        .find(|path| Path::new(path).is_file())?;
    // Clipboard input is an in-memory string. The only file loaded is the
    // installed stylesheet used by OOMLConverter in the reference.
    unsafe {
        let status = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _apartment = if status == RPC_E_CHANGED_MODE {
            None
        } else {
            status.ok().ok()?;
            Some(Apartment)
        };
        let source = document().ok()?;
        let stylesheet = document().ok()?;
        for property in ["AllowDocumentFunction", "AllowXsltScript"] {
            stylesheet
                .setProperty(&BSTR::from(property), &VARIANT::from(false))
                .ok()?;
        }
        if source.loadXML(&BSTR::from(xml)).ok()? == VARIANT_FALSE
            || stylesheet.load(&VARIANT::from(path)).ok()? == VARIANT_FALSE
        {
            return None;
        }
        source.transformNode(&stylesheet).ok()?.try_into().ok()
    }
}
