// Build these tests only with the feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the command runner - Purpose: Drive the real built program
use std::process::{Command, Stdio};

// Define a function called request with a method, an address, headers and a body - Purpose: Prepare the local look-alikes, which only listen on this computer
fn request(method: &str, url: &str, headers: &[&str], body: &[u8]) -> u16 {
    // Import writing - Purpose: Send the body on standard input
    use std::io::Write;
    // Build the command - Purpose: Quiet, printing only the status code
    let mut command = Command::new("curl");
    // Add the fixed arguments - Purpose: A time limit and the status
    command.args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}", "-X", method, "--data-binary", "@-", url]);
    // Loop block: add each header - Purpose: Content type and signatures
    for header in headers { command.args(["-H", header]); }
    // Start it - Purpose: With pipes
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("curl is needed");
    // Send the body - Purpose: Then close the pipe
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Return the status code - Purpose: Zero means no answer
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).trim().parse().unwrap_or(0)
}

// Define a function called azurite with a method, a container, a blob name and a body - Purpose: Azurite accepts only signed requests, so Python signs them with the published emulator key, which is not a secret
fn azurite(method: &str, container: &str, blob: &str, body: &[u8]) -> u16 {
    // Import writing - Purpose: Send the body on standard input
    use std::io::Write;
    // Write the signing script - Purpose: The standard library is enough
    let script = "import base64,email.utils,hashlib,hmac,sys,urllib.request\nmethod,container,blob=sys.argv[1:4]\nbody=sys.stdin.buffer.read()\nheaders={'x-ms-date':email.utils.formatdate(usegmt=True),'x-ms-version':'2021-08-06','Content-Type':'application/octet-stream'}\nif blob: headers['x-ms-blob-type']='BlockBlob'\nsigned=''.join(k+':'+headers[k]+'\\n' for k in sorted(headers) if k.startswith('x-ms-'))\nresource='/devstoreaccount1/devstoreaccount1/'+container+('/'+blob if blob else '\\nrestype:container')\ntext='\\n'.join([method,'','',str(len(body) or ''),'',headers['Content-Type'],'','','','','',''])+'\\n'+signed+resource\nmark=base64.b64encode(hmac.new(base64.b64decode('Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw=='),text.encode(),hashlib.sha256).digest()).decode()\nheaders['Authorization']='SharedKey devstoreaccount1:'+mark\nurl='http://127.0.0.1:10000/devstoreaccount1/'+container+('/'+blob if blob else '?restype=container')\ntry: print(urllib.request.urlopen(urllib.request.Request(url,data=body,headers=headers,method=method),timeout=30).status)\nexcept urllib.error.HTTPError as e: print(e.code)\n";
    // Start Python in isolated mode - Purpose: No local module can be picked up
    let mut child = Command::new("python3").args(["-I", "-c", script, method, container, blob]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("python3 is needed");
    // Send the body - Purpose: Then close the pipe
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Return the status code - Purpose: Zero means no answer
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).trim().parse().unwrap_or(0)
}

// Define a function called gate with environment pairs and arguments - Purpose: Run the real program with dummy credentials only
fn gate(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run it with a cleared environment - Purpose: No real credential can leak in
    let output = Command::new(env!("CARGO_BIN_EXE_conversion_equivalence_gate")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and texts - Purpose: Checked by the tests
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string())
}

// Define a function called enabled with no inputs - Purpose: A plain cargo test never touches the network
fn enabled() -> bool {
    // Read the switch - Purpose: Only the value 1 turns these tests on
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Conditional block: say that nothing ran - Purpose: A silent pass would mislead
    if !on { eprintln!("SKIPPED: set EMULATOR_TESTS=1 to run the storage emulator tests"); }
    // Return the switch - Purpose: The test leaves early when off
    on
}

// Define a function called read_and_compare with environment pairs, an address maker and whether writing is expected to work - Purpose: The same proof on every look-alike
fn read_and_compare(environment: &[(&str, &str)], address: &dyn Fn(&str) -> String, writes: bool) {
    // Run the slice example reading every input from the store - Purpose: Real adapter, real protocol
    let (code, output, errors) = gate(environment, &["compare", "--original", &address("original.csv"), "--converted", &address("converted.csv"), "--budget", &address("budget.json")]);
    // Check the answer equals the local recorded one - Purpose: Same result on every platform
    assert_eq!((code, output), (1, std::fs::read_to_string("conformance/cases/compare_slice_fails/expected_output.txt").unwrap()), "{errors}");
    // Check a missing object - Purpose: Exit code three
    assert_eq!(gate(environment, &["check_schema", "--budget", &address("absent.json")]).0, 3);
    // Conditional block: write a report and read it back - Purpose: Prove the write path where the look-alike allows it
    if writes {
        // Write the report - Purpose: Through the adapter
        let (code, _, errors) = gate(environment, &["compare", "--original", &address("original.csv"), "--converted", &address("converted.csv"), "--budget", &address("budget.json"), "--output", &address("report.txt")]);
        // Check the write worked - Purpose: The gate still reports the finding
        assert_eq!(code, 1, "{errors}");
        // Read the report back as a budget - Purpose: A readable object that is not a budget gives two and a missing one three
        assert_eq!(gate(environment, &["check_schema", "--budget", &address("report.txt")]).0, 2);
    }
}

// Define a function called inputs with no inputs - Purpose: The three committed example files
fn inputs() -> [(&'static str, Vec<u8>); 3] {
    // Read them - Purpose: Uploaded to each look-alike
    [("original.csv", "region_original.csv"), ("converted.csv", "region_converted.csv"), ("budget.json", "slice_budget.json")].map(|(name, file)| (name, std::fs::read(format!("conformance/inputs/{file}")).unwrap()))
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The Amazon path against moto
fn test_amazon_look_alike() {
    // Leave early when off - Purpose: No network by default
    if !enabled() { return; }
    // Name a bucket unique to this tool - Purpose: The emulators are shared
    let bucket = format!("conversion-equivalence-gate-{}", std::process::id());
    // Give a signature shaped header - Purpose: The look-alike only checks its shape
    let signed = "Authorization: AWS4-HMAC-SHA256 Credential=testing/20260101/us-east-1/s3/aws4_request, SignedHeaders=host, Signature=0";
    // Create the bucket - Purpose: It must exist
    assert_eq!(request("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[signed], b""), 200, "moto did not answer");
    // Loop block: upload each input - Purpose: Seed the store
    for (name, bytes) in inputs() { assert_eq!(request("PUT", &format!("http://127.0.0.1:5001/{bucket}/{name}"), &[signed, "Content-Type: application/octet-stream"], &bytes), 200); }
    // Run the checks - Purpose: Read and write
    read_and_compare(&[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ACCESS_KEY_ID", "testing"), ("AWS_SECRET_ACCESS_KEY", "testing"), ("AWS_REGION", "us-east-1"), ("AWS_ALLOW_HTTP", "true")], &|name| format!("s3://{bucket}/{name}"), true);
    // Loop block: remove the objects and the bucket - Purpose: Leave the shared emulator clean
    for name in ["original.csv", "converted.csv", "budget.json", "report.txt", ""] { request("DELETE", &format!("http://127.0.0.1:5001/{bucket}/{name}"), &[signed], b""); }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The Azure path against Azurite
fn test_azure_look_alike() {
    // Leave early when off - Purpose: No network by default
    if !enabled() { return; }
    // Name a container unique to this tool - Purpose: The emulators are shared
    let container = format!("conversion-equivalence-gate-{}", std::process::id());
    // Give the standard emulator settings - Purpose: The library knows the public emulator account
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true"), ("AZURE_ALLOW_HTTP", "true"), ("AZURITE_BLOB_STORAGE_URL", "http://127.0.0.1:10000")];
    // Create the container - Purpose: It must exist
    assert_eq!(azurite("PUT", &container, "", b""), 201, "Azurite did not answer");
    // Loop block: upload each input - Purpose: Seed the store
    for (name, bytes) in inputs() { assert_eq!(azurite("PUT", &container, name, &bytes), 201); }
    // Run the checks - Purpose: Read and write
    read_and_compare(&environment, &|name| format!("abfss://{container}@devstoreaccount1.dfs.core.windows.net/{name}"), true);
    // Remove the container - Purpose: Leave the shared emulator clean
    azurite("DELETE", &container, "", b"");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The Google read path against fake-gcs-server and the storage testbench
fn test_google_look_alikes_read_only() {
    // Leave early when off - Purpose: No network by default
    if !enabled() { return; }
    // Loop block: run against the Google look-alike that serves reads - Purpose: The storage testbench omits headers the library needs, so it is not used
    for (port, name) in [(4443, "fake")] {
        // Name a bucket unique to this tool and run - Purpose: The emulators are shared
        let bucket = format!("conversion-equivalence-gate-{name}-{}", std::process::id());
        // Create the bucket - Purpose: It must exist
        assert_eq!(request("POST", &format!("http://127.0.0.1:{port}/storage/v1/b?project=test"), &["Content-Type: application/json"], format!("{{\"name\":\"{bucket}\"}}").as_bytes()), 200, "port {port} did not answer");
        // Loop block: upload each input - Purpose: Seed through the store's own interface
        for (object, bytes) in inputs() { assert_eq!(request("POST", &format!("http://127.0.0.1:{port}/upload/storage/v1/b/{bucket}/o?uploadType=media&name={object}"), &["Content-Type: application/octet-stream"], &bytes), 200); }
        // Run the read checks - Purpose: No write
        read_and_compare(&[("STORAGE_EMULATOR_HOST", &format!("http://127.0.0.1:{port}"))], &|object| format!("gs://{bucket}/{object}"), false);
        // Loop block: remove the objects - Purpose: Leave the shared emulator clean
        for (object, _) in inputs() { request("DELETE", &format!("http://127.0.0.1:{port}/storage/v1/b/{bucket}/o/{object}"), &[], b""); }
        // Remove the bucket - Purpose: Leave the shared emulator clean
        request("DELETE", &format!("http://127.0.0.1:{port}/storage/v1/b/{bucket}"), &[], b"");
    }
}
