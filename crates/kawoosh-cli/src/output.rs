use kawoosh_core::extraction::ExtractionResult;
use kawoosh_core::response::{HttpResponse, ResponseBody};
use kawoosh_core::runner::RunResult;

pub fn print_request_line(method: &str, url: &str) {
    eprintln!("-> {} {}", method, url);
}

pub fn print_response_summary(response: &HttpResponse) {
    eprintln!(
        "<- {} {} ({:.0?})",
        response.status, response.status_text, response.duration
    );
}

pub fn print_response_headers(response: &HttpResponse) {
    if response.headers.is_empty() {
        return;
    }
    eprintln!();
    eprintln!("Headers:");
    let mut keys: Vec<&String> = response.headers.keys().collect();
    keys.sort();
    for key in keys {
        eprintln!("  {}: {}", key, response.headers[key]);
    }
}

pub fn print_response_body(response: &HttpResponse) {
    if response.exceeds_display_threshold() {
        eprintln!(
            "\nBody: ({} bytes, too large to display)",
            response.body_size()
        );
        return;
    }
    match &response.body {
        ResponseBody::Text(text) => {
            if text.is_empty() {
                return;
            }
            eprintln!();
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(text) {
                if let Ok(pretty) = serde_json::to_string_pretty(&json) {
                    println!("{}", pretty);
                    return;
                }
            }
            println!("{}", text);
        }
        ResponseBody::Binary(bytes) => {
            eprintln!("\nBody: ({} bytes, binary)", bytes.len());
        }
    }
}

pub fn print_extraction(extraction: &ExtractionResult) {
    for (name, value) in &extraction.variables {
        eprintln!("  Extracted: {} = {}", name, value);
    }
    if extraction.assertions_passed {
        eprintln!("  Assertions passed");
    } else {
        for failure in &extraction.assertion_failures {
            eprintln!("  FAIL: {}", failure);
        }
    }
}

pub fn print_collection_results(results: &[RunResult], success: bool) {
    eprintln!();
    if success {
        eprintln!("All {} requests passed.", results.len());
    } else {
        let failed = results
            .iter()
            .filter(|r| {
                r.extraction
                    .as_ref()
                    .map_or(false, |e| !e.assertions_passed)
            })
            .count();
        eprintln!(
            "{} of {} requests had assertion failures.",
            failed,
            results.len()
        );
    }
}
