// lakerek ship shop.lak:  a folder with everything Docker, Kubernetes, Amazon and Azure need to run the program
use crate::*;

// what a program needs from the place it runs in, read from its own words
#[derive(Default)]
struct Needs {
    port: u16,                                // 0: it isn't a server
    settings: Vec<(String, Option<String>)>,  // setting("DB")   setting("PORT", "8080")
    db: Option<String>,                       // the setting with the address of the database
    db_file: Option<String>,                  // a database in a file
    writes: Vec<String>,                      // why it can't run on many computers at once
    files: Vec<PathBuf>,                      // the files and folders next to it that it uses
    sizes: Vec<String>,
    stays: bool,                              // it goes on until somebody stops it
}
fn look_at(lines: &[(usize, Vec<Tok>)], dir: &Path) -> Needs {
    let mut n = Needs::default();
    let text = |t: Option<&Tok>| match t { Some(Tok::Str(s)) => Some(s.clone()), _ => None };
    // setting("DB")  after a word like  open_database
    let setting = |t: &[Tok], k: usize| -> Option<(String, Option<String>)> {
        if !matches!(t.get(k).and_then(|x| x.id()), Some("setting" | "env")) { return None; }
        let k = if t.get(k + 1).map_or(false, |x| x.is("(")) { k + 2 } else { k + 1 };
        let name = text(t.get(k))?;
        let ready = if t.get(k + 1).map_or(false, |x| x.is(",")) { text(t.get(k + 2)).or_else(|| match t.get(k + 2) { Some(Tok::Num(v)) => Some(v.to_string()), _ => None }) } else { None };
        Some((name, ready))
    };
    for (_, t) in lines {
        for k in (0..t.len()).rev() {
            if let Some(s) = setting(t, k) {
                if !n.settings.iter().any(|x| x.0 == s.0) { n.settings.push(s); }
            }
            let open = |k: usize| if t.get(k + 1).map_or(false, |x| x.is("(")) { k + 2 } else { k + 1 };
            match t[k].id() {
                // a  loop  with nothing after it never ends by itself
                Some("loop") if t.len() == 1 => n.stays = true,
                Some("serve") if k == 0 || !t[k - 1].is(".") => {
                    let at = t[k + 1..].iter().find_map(|x| match x { Tok::Num(v) => Some(*v as u16), Tok::Str(s) => s.parse().ok(), _ => None });
                    n.port = at.filter(|p| *p > 0).unwrap_or(8080);
                }
                Some("open_database") => match (setting(t, open(k)), text(t.get(open(k)))) {
                    (Some(s), _) => {
                        // setting("DB", "shop.db")  is a file while you make it. Where it's shipped to it has to be a real address
                        if s.1.as_ref().map_or(false, |r| !r.starts_with("postgres")) { for x in n.settings.iter_mut().filter(|x| x.0 == s.0) { x.1 = None; } }
                        n.db = Some(s.0);
                    }
                    (_, Some(f)) if !f.starts_with("postgres") => n.db_file = Some(f),
                    _ => {}
                },
                _ => {}
            }
            // the files it names, if they're there. Never the ones with secrets in them
            // the name of a setting isn't a file:  setting("REPORTS", "reports")
            let is_name = k > 0 && (matches!(t[k - 1].id(), Some("setting" | "env" | "cloud_secret")) || k > 1 && t[k - 1].is("(") && matches!(t[k - 2].id(), Some("setting" | "env" | "cloud_secret")));
            if let Some(f) = text(t.get(k)).filter(|_| !is_name).filter(|f| !f.is_empty() && f.len() < 200 && !f.contains("..") && !f.contains(['*', '?', '\n', ':']) && !f.starts_with(['/', '\\'])) {
                let low = f.to_lowercase();
                let p = PathBuf::from(&f);
                if low != "." && !low.contains("secret") && !low.contains(".env") && !low.ends_with(".db") && !low.ends_with(".log") && dir.join(&p).exists() && !n.files.contains(&p) { n.files.push(p); }
            }
        }
    }
    n
}

// a password must never end up in a picture of the program that others can download
fn copy_all(from: &Path, to: &Path) -> std::io::Result<u64> {
    if from.is_file() {
        if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
        return std::fs::copy(from, to);
    }
    let mut n = 0;
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_lowercase();
        if name.starts_with('.') || name.contains("secret") || name == "node_modules" || name.ends_with(".db") { continue; }
        n += copy_all(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(n)
}

pub fn make(path: &Path, lines: &[(usize, Vec<Tok>)], code: &str, saved: bool, written: &[String]) -> Result<i32, String> {
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
    let stem = path.file_stem().map_or("program".into(), |s| s.to_string_lossy().to_lowercase());
    let mut name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    name = name.trim_matches('-').chars().take(40).collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) { name = format!("app-{}", name).trim_end_matches('-').to_string(); }
    let mut n = look_at(lines, &dir);
    if saved { n.writes.push("it keeps `saved` values in a file on its own disk".into()); }
    if n.db.is_none() { if let Some(f) = &n.db_file { n.writes.push(format!("its database is a file ({})", f)); } }
    if n.port > 0 { if let Some(v) = written.first() { n.writes.push(format!("it keeps {} in memory, and each copy would have its own", v)); } }
    let out = dir.join(format!("{}-ship", stem));
    std::fs::create_dir_all(&out).map_err(|e| format!("I couldn't make the folder {}: {}", out.display(), e))?;
    let files = out.join("files");
    if files.exists() { std::fs::remove_dir_all(&files).map_err(|e| e.to_string())?; }
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    std::fs::write(files.join("about.txt"), "The files the program uses go here, next to it.\n").map_err(|e| e.to_string())?;
    let size = n.files.iter().filter_map(|f| copy_all(&dir.join(f), &files.join(f)).ok()).sum::<u64>();
    n.sizes = n.files.iter().map(|f| f.display().to_string().replace('\\', "/")).collect();
    let copies = if n.writes.is_empty() && n.port > 0 { 2 } else { 1 };
    let keeps_files = saved || n.db.is_none() && n.db_file.is_some();
    // the settings somebody has to fill in
    let ask: Vec<&(String, Option<String>)> = n.settings.iter().filter(|s| s.0 != "PORT").collect();
    let has_db = n.db.is_some();

    let put = |f: &str, t: String| std::fs::write(out.join(f), t).map_err(|e| format!("I couldn't write {}: {}", out.join(f).display(), e));
    put("app.rs", code.to_string())?;
    put(".dockerignore", "*\n!app.rs\n!files\n".into())?;
    let flags = if code.contains("catch_unwind") { "" } else { "-C panic=abort " };
    let expose = if n.port > 0 { format!("ENV LAKEREK_SERVER=everyone PORT={0}\nEXPOSE {0}\nHEALTHCHECK --interval=30s --timeout=5s CMD curl -fsS http://127.0.0.1:${{PORT}}/health || exit 1\n", n.port) } else { String::new() };
    put("Dockerfile", format!("# Made by  lakerek ship {f}  (Lakerek {VERSION}). Make it again after you change the program.
#   docker build -t {name} .
#   docker run -p {p}:{p} {name}
FROM rust:1-slim-bookworm AS build
WORKDIR /build
COPY app.rs .
RUN rustc --edition 2021 -O -C strip=symbols {flags}--crate-name app -o app app.rs

FROM debian:bookworm-slim
# curl opens web addresses, OpenSSL keeps the line to a database private, and SQLite is the small database
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libssl3 libsqlite3-0 tzdata && rm -rf /var/lib/apt/lists/* && useradd --uid 10001 --no-create-home app && mkdir /data && chown app /data
WORKDIR /data
COPY --from=build /build/app /usr/local/bin/app
COPY --chown=app files/ /data/
{keep}USER 10001
{expose}ENTRYPOINT {start}
", keep = if keeps_files { "# the disk that keeps what it saves goes over /data, so its own files are put there when it starts\nCOPY files/ /files/\n" } else { "" }, start = if keeps_files { "[\"/bin/sh\", \"-c\", \"cp -r /files/. /data/ 2>/dev/null; exec /usr/local/bin/app\"]" } else { "[\"/usr/local/bin/app\"]" }, f = path.file_name().unwrap_or_default().to_string_lossy(), p = n.port.max(1)))?;

    // ---- on one computer, with a database next to it ----
    let mut env = String::new();
    for (s, ready) in &ask {
        env.push_str(&if Some(s) == n.db.as_ref() { format!("      {}: postgres://app:${{DB_PASSWORD}}@db:5432/app?sslmode=disable\n", s) } else if let Some(r) = ready { format!("      {}: ${{{}:-{}}}\n", s, s, r) } else { format!("      {0}: ${{{0}:?put {0}=... in a file called .env next to this one}}\n", s) });
    }
    let env = if env.is_empty() { String::new() } else { format!("    environment:\n{}", env) };
    put("compose.yaml", format!("# The program{and} on this computer:   docker compose up --build
services:
  app:
    build: .
{ports}{env}    read_only: true
    tmpfs: [/tmp]
{disk}    restart: {again}
{needs}{db}{dbv}",
        disk = if keeps_files { "    volumes: [data:/data]\n" } else { "" }, again = if n.port > 0 || n.stays { "unless-stopped" } else { "\"no\"" }, and = if has_db { " and a PostgreSQL database" } else { "" },
        ports = if n.port > 0 { format!("    ports: [\"{0}:{0}\"]\n", n.port) } else { String::new() },
        needs = if has_db { "    depends_on:\n      db: {condition: service_healthy}\n" } else { "" },
        db = if has_db { "  db:\n    image: postgres:17\n    environment:\n      POSTGRES_USER: app\n      POSTGRES_DB: app\n      POSTGRES_PASSWORD: ${DB_PASSWORD:?put DB_PASSWORD=... (letters and numbers) in a file called .env next to this one}\n    volumes: [db:/var/lib/postgresql/data]\n    healthcheck:\n      test: [CMD-SHELL, pg_isready -U app]\n      interval: 3s\n      retries: 20\n    restart: unless-stopped\n" } else { "" },
        dbv = match (keeps_files, has_db) { (true, true) => "volumes:\n  data:\n  db:\n", (true, false) => "volumes:\n  data:\n", (false, true) => "volumes:\n  db:\n", _ => "" }))?;

    // ---- Kubernetes ----
    let why = if n.writes.is_empty() { String::new() } else { format!("  # one copy only: {}\n", n.writes.join(", and ")) };
    let probes = if n.port > 0 { "          ports: [{name: http, containerPort: PORT}]\n          startupProbe: {httpGet: {path: /health, port: http}, failureThreshold: 30, periodSeconds: 2}\n          readinessProbe: {httpGet: {path: /health, port: http}, periodSeconds: 2, failureThreshold: 1}\n          livenessProbe: {tcpSocket: {port: http}, periodSeconds: 10}\n".replace("PORT", &n.port.to_string()) } else { String::new() };
    let mut k8s = format!("# The program on Kubernetes:   kubectl apply -f kubernetes.yaml
# First put the picture of the program where your cluster can get it, and change `image` below.
apiVersion: apps/v1
kind: Deployment
metadata: {{name: {name}, labels: {{app: {name}}}}}
spec:
{why}  replicas: {copies}
  strategy: {strategy}
  selector: {{matchLabels: {{app: {name}}}}}
  template:
    metadata: {{labels: {{app: {name}}}}}
    spec:
      terminationGracePeriodSeconds: 30
      automountServiceAccountToken: false
      securityContext: {{runAsNonRoot: true, runAsUser: 10001, fsGroup: 10001, seccompProfile: {{type: RuntimeDefault}}}}
      containers:
        - name: app
          image: {name}:latest
          imagePullPolicy: IfNotPresent
{probes}          env: [{{name: LAKEREK_PROXIES, value: \"{proxies}\"}}]
          envFrom: [{{secretRef: {{name: {name}, optional: {optional}}}}}]
          resources: {{requests: {{cpu: 100m, memory: 64Mi}}, limits: {{memory: 512Mi}}}}
          securityContext: {{allowPrivilegeEscalation: false, readOnlyRootFilesystem: true, capabilities: {{drop: [ALL]}}}}
          volumeMounts: [{{name: tmp, mountPath: /tmp}}{mount}]
      volumes:
        - {{name: tmp, emptyDir: {{}}}}
{disk}", strategy = if copies > 1 { "{rollingUpdate: {maxUnavailable: 0, maxSurge: 1}}" } else if keeps_files { "{type: Recreate}" } else { "{rollingUpdate: {maxUnavailable: 0, maxSurge: 1}}" },
        proxies = (n.port > 0) as u8, optional = ask.iter().all(|s| s.1.is_some()),
        mount = if keeps_files { ", {name: data, mountPath: /data}" } else { "" },
        disk = if keeps_files { format!("        - {{name: data, persistentVolumeClaim: {{claimName: {}}}}}\n---\napiVersion: v1\nkind: PersistentVolumeClaim\nmetadata: {{name: {}}}\nspec: {{accessModes: [ReadWriteOnce], resources: {{requests: {{storage: 1Gi}}}}}}\n", name, name) } else { String::new() });
    // a program that comes to an end is a job: it runs once, and again if it went wrong
    if n.port == 0 && !n.stays {
        k8s = k8s.replacen("apiVersion: apps/v1\nkind: Deployment", "# To run it every night instead, put this in a CronJob.\napiVersion: batch/v1\nkind: Job", 1);
        let a = k8s.find("  replicas: ").unwrap_or(0);
        let z = k8s.find("  template:\n").unwrap_or(a);
        k8s.replace_range(a..z, "  backoffLimit: 3\n  ttlSecondsAfterFinished: 86400\n");
        k8s = k8s.replacen("    spec:\n", "    spec:\n      restartPolicy: Never\n", 1);
        k8s = k8s.replacen(&why, "", 1);
    }
    if n.port > 0 {
        k8s.push_str(&format!("---\napiVersion: v1\nkind: Service\nmetadata: {{name: {name}}}\nspec: {{selector: {{app: {name}}}, ports: [{{name: http, port: 80, targetPort: http}}]}}\n"));
    }
    if copies > 1 {
        k8s.push_str(&format!("---\n# more copies when it's busy, from 2 up to 10\napiVersion: autoscaling/v2\nkind: HorizontalPodAutoscaler\nmetadata: {{name: {name}}}\nspec:\n  scaleTargetRef: {{apiVersion: apps/v1, kind: Deployment, name: {name}}}\n  minReplicas: 2\n  maxReplicas: 10\n  metrics: [{{type: Resource, resource: {{name: cpu, target: {{type: Utilization, averageUtilization: 70}}}}}}]\n---\n# one copy stays on while the cluster is being looked after\napiVersion: policy/v1\nkind: PodDisruptionBudget\nmetadata: {{name: {name}}}\nspec: {{minAvailable: 1, selector: {{matchLabels: {{app: {name}}}}}}}\n"));
    }
    put("kubernetes.yaml", k8s)?;
    let keys: Vec<String> = ask.iter().filter(|s| s.1.is_none()).map(|s| s.0.clone()).collect();
    if n.port > 0 {
        put("aws-lambda.yaml", aws_lambda(&name, &keys))?;
        put("aws-ecs.yaml", aws_ecs(&name, n.port, copies, &keys))?;
        put("azure.bicep", azure(&name, n.port, copies, &keys))?;
    }
    put("READ ME.md", read_me(&name, &n, copies, &keys, &path.file_name().unwrap_or_default().to_string_lossy()))?;
    println!("Made the folder {}", out.display());
    println!("  Docker: Dockerfile and compose.yaml      Kubernetes: kubernetes.yaml{}", if n.port > 0 { "\n  Amazon: aws-ecs.yaml or aws-lambda.yaml   Azure: azure.bicep" } else { "" });
    if !n.sizes.is_empty() { println!("  Copied what it uses: {} ({} KB)", n.sizes.join(", "), (size + 1023) / 1024); }
    if !keys.is_empty() { println!("  Settings to fill in: {}", keys.join(", ")); }
    if !n.writes.is_empty() { println!("  It runs as one copy, because {}.\n  A PostgreSQL database lets it run on many computers at once.", n.writes.join(", and ")); }
    println!("\nREAD ME.md in there has the commands, one by one.");
    Ok(0)
}

fn aws_name(n: &str) -> String { n.split(|c: char| !c.is_ascii_alphanumeric()).map(|w| { let w = w.to_lowercase(); w[..1.min(w.len())].to_uppercase() + &w[1.min(w.len())..] }).collect() }
fn aws_params(keys: &[String]) -> String {
    keys.iter().map(|k| format!("  {}: {{Type: String, NoEcho: true, Description: the setting {}}}\n", aws_name(k), k)).collect()
}
fn aws_lambda(name: &str, keys: &[String]) -> String {
    let env: String = keys.iter().map(|k| format!("          {}: !Ref {}\n", k, aws_name(k))).collect();
    format!("# On Amazon, only on (and only paid for) while somebody uses it:
#   aws cloudformation deploy --template-file aws-lambda.yaml --stack-name {name} --capabilities CAPABILITY_IAM --parameter-overrides Image=...
AWSTemplateFormatVersion: '2010-09-09'
Parameters:
  Image: {{Type: String, Description: the program's address in Amazon ECR}}
{}Resources:
  Role:
    Type: AWS::IAM::Role
    Properties:
      AssumeRolePolicyDocument: {{Version: '2012-10-17', Statement: [{{Effect: Allow, Principal: {{Service: lambda.amazonaws.com}}, Action: 'sts:AssumeRole'}}]}}
      ManagedPolicyArns: [!Sub 'arn:${{AWS::Partition}}:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole']
  App:
    Type: AWS::Lambda::Function
    Properties:
      PackageType: Image
      Code: {{ImageUri: !Ref Image}}
      Role: !GetAtt Role.Arn
      MemorySize: 512
      Timeout: 30
      Environment:
        Variables:
          LAKEREK_SERVER: everyone
{env}  Address:
    Type: AWS::Lambda::Url
    Properties: {{TargetFunctionArn: !Ref App, AuthType: NONE}}
  Everyone:
    Type: AWS::Lambda::Permission
    Properties: {{FunctionName: !Ref App, Action: 'lambda:InvokeFunctionUrl', Principal: '*', FunctionUrlAuthType: NONE}}
Outputs:
  Address: {{Value: !GetAtt Address.FunctionUrl}}
", aws_params(keys))
}
fn aws_ecs(name: &str, port: u16, copies: usize, keys: &[String]) -> String {
    let env: String = keys.iter().map(|k| format!("            - {{Name: {}, ValueFrom: !Ref Secret{}}}\n", k, aws_name(k))).collect();
    let secrets: String = keys.iter().map(|k| format!("  Secret{}:\n    Type: AWS::SecretsManager::Secret\n    Properties: {{SecretString: !Ref {}}}\n", aws_name(k), aws_name(k))).collect();
    let read = if keys.is_empty() { String::new() } else { format!("      Policies:\n        - PolicyName: settings\n          PolicyDocument: {{Version: '2012-10-17', Statement: [{{Effect: Allow, Action: 'secretsmanager:GetSecretValue', Resource: [{}]}}]}}\n", keys.iter().map(|k| format!("!Ref Secret{}", aws_name(k))).collect::<Vec<_>>().join(", ")) };
    let env = if env.is_empty() { String::new() } else { format!("          Secrets:\n{}", env) };
    let scale = if copies > 1 { format!("  Scale:\n    Type: AWS::ApplicationAutoScaling::ScalableTarget\n    Properties: {{ServiceNamespace: ecs, ScalableDimension: 'ecs:service:DesiredCount', ResourceId: !Sub 'service/${{Cluster}}/${{Service.Name}}', MinCapacity: {}, MaxCapacity: 10}}\n  Busy:\n    Type: AWS::ApplicationAutoScaling::ScalingPolicy\n    Properties:\n      PolicyName: busy\n      PolicyType: TargetTrackingScaling\n      ScalingTargetId: !Ref Scale\n      TargetTrackingScalingPolicyConfiguration: {{TargetValue: 70, PredefinedMetricSpecification: {{PredefinedMetricType: ECSServiceAverageCPUUtilization}}}}\n", copies) } else { String::new() };
    format!("# On Amazon, always on, with a front door that shares the visitors out:
#   aws cloudformation deploy --template-file aws-ecs.yaml --stack-name {name} --capabilities CAPABILITY_IAM --parameter-overrides Image=... Vpc=... Subnets=...,...
AWSTemplateFormatVersion: '2010-09-09'
Parameters:
  Image: {{Type: String, Description: the program's address in Amazon ECR}}
  Vpc: {{Type: 'AWS::EC2::VPC::Id'}}
  Subnets: {{Type: 'List<AWS::EC2::Subnet::Id>', Description: two public ones or more}}
  Certificate: {{Type: String, Default: '', Description: 'the certificate for https, from AWS Certificate Manager'}}
{}Conditions:
  Private: !Not [!Equals [!Ref Certificate, '']]
Resources:
{secrets}  Cluster: {{Type: 'AWS::ECS::Cluster'}}
  Logs: {{Type: 'AWS::Logs::LogGroup', Properties: {{RetentionInDays: 30}}}}
  StartRole:
    Type: AWS::IAM::Role
    Properties:
      AssumeRolePolicyDocument: {{Version: '2012-10-17', Statement: [{{Effect: Allow, Principal: {{Service: ecs-tasks.amazonaws.com}}, Action: 'sts:AssumeRole'}}]}}
      ManagedPolicyArns: [!Sub 'arn:${{AWS::Partition}}:iam::aws:policy/service-role/AmazonECSTaskExecutionRolePolicy']
{read}  # what the program itself may do on Amazon: add your own policies here
  AppRole:
    Type: AWS::IAM::Role
    Properties:
      AssumeRolePolicyDocument: {{Version: '2012-10-17', Statement: [{{Effect: Allow, Principal: {{Service: ecs-tasks.amazonaws.com}}, Action: 'sts:AssumeRole'}}]}}
  Task:
    Type: AWS::ECS::TaskDefinition
    Properties:
      RequiresCompatibilities: [FARGATE]
      NetworkMode: awsvpc
      Cpu: '256'
      Memory: '512'
      ExecutionRoleArn: !GetAtt StartRole.Arn
      TaskRoleArn: !GetAtt AppRole.Arn
      ContainerDefinitions:
        - Name: app
          Image: !Ref Image
          PortMappings: [{{ContainerPort: {port}}}]
          StopTimeout: 30
          Environment: [{{Name: LAKEREK_PROXIES, Value: '1'}}]
{env}          LogConfiguration: {{LogDriver: awslogs, Options: {{awslogs-group: !Ref Logs, awslogs-region: !Ref 'AWS::Region', awslogs-stream-prefix: app}}}}
  DoorRules:
    Type: AWS::EC2::SecurityGroup
    Properties:
      GroupDescription: visitors reach the front door
      VpcId: !Ref Vpc
      SecurityGroupIngress: [{{IpProtocol: tcp, FromPort: 80, ToPort: 80, CidrIp: 0.0.0.0/0}}, {{IpProtocol: tcp, FromPort: 443, ToPort: 443, CidrIp: 0.0.0.0/0}}]
  AppRules:
    Type: AWS::EC2::SecurityGroup
    Properties:
      GroupDescription: only the front door reaches the program
      VpcId: !Ref Vpc
      SecurityGroupIngress: [{{IpProtocol: tcp, FromPort: {port}, ToPort: {port}, SourceSecurityGroupId: !Ref DoorRules}}]
  Door:
    Type: AWS::ElasticLoadBalancingV2::LoadBalancer
    Properties: {{Subnets: !Ref Subnets, SecurityGroups: [!Ref DoorRules]}}
  Copies:
    Type: AWS::ElasticLoadBalancingV2::TargetGroup
    Properties:
      VpcId: !Ref Vpc
      Port: {port}
      Protocol: HTTP
      TargetType: ip
      HealthCheckPath: /health
      HealthCheckIntervalSeconds: 10
      HealthyThresholdCount: 2
      TargetGroupAttributes: [{{Key: deregistration_delay.timeout_seconds, Value: '10'}}]
  Plain:
    Type: AWS::ElasticLoadBalancingV2::Listener
    Properties:
      LoadBalancerArn: !Ref Door
      Port: 80
      Protocol: HTTP
      DefaultActions:
        - !If [Private, {{Type: redirect, RedirectConfig: {{Protocol: HTTPS, Port: '443', StatusCode: HTTP_301}}}}, {{Type: forward, TargetGroupArn: !Ref Copies}}]
  Safe:
    Type: AWS::ElasticLoadBalancingV2::Listener
    Condition: Private
    Properties:
      LoadBalancerArn: !Ref Door
      Port: 443
      Protocol: HTTPS
      SslPolicy: ELBSecurityPolicy-TLS13-1-2-2021-06
      Certificates: [{{CertificateArn: !Ref Certificate}}]
      DefaultActions: [{{Type: forward, TargetGroupArn: !Ref Copies}}]
  Service:
    Type: AWS::ECS::Service
    DependsOn: Plain
    Properties:
      Cluster: !Ref Cluster
      TaskDefinition: !Ref Task
      LaunchType: FARGATE
      DesiredCount: {copies}
      HealthCheckGracePeriodSeconds: 60
      DeploymentConfiguration: {{MinimumHealthyPercent: {least}, MaximumPercent: {most}, DeploymentCircuitBreaker: {{Enable: true, Rollback: true}}}}
      NetworkConfiguration: {{AwsvpcConfiguration: {{Subnets: !Ref Subnets, SecurityGroups: [!Ref AppRules], AssignPublicIp: ENABLED}}}}
      LoadBalancers: [{{ContainerName: app, ContainerPort: {port}, TargetGroupArn: !Ref Copies}}]
{scale}Outputs:
  Address: {{Value: !Sub 'http://${{Door.DNSName}}'}}
", aws_params(keys), least = if copies > 1 { 100 } else { 0 }, most = if copies > 1 { 200 } else { 100 })
}
fn azure(name: &str, port: u16, copies: usize, keys: &[String]) -> String {
    let low = |k: &str| k.to_lowercase().replace('_', "-");
    let var = |k: &str| { let n = aws_name(k); format!("the{}", n) };
    let params: String = keys.iter().map(|k| format!("@secure()\n@description('the setting {}')\nparam {} string\n", k, var(k))).collect();
    let secrets: String = keys.iter().map(|k| format!("        {{ name: '{}', value: {} }}\n", low(k), var(k))).collect();
    let env: String = keys.iter().map(|k| format!("            {{ name: '{}', secretRef: '{}' }}\n", k, low(k))).collect();
    format!("// On Azure, in Container Apps:
//   az deployment group create --resource-group my-group --template-file azure.bicep --parameters image=... registry=...
@description('the program, like my-registry.azurecr.io/{name}:1')
param image string
@description('the name of your registry, without .azurecr.io')
param registry string
param location string = resourceGroup().location
{params}
resource store 'Microsoft.ContainerRegistry/registries@2023-07-01' existing = {{ name: registry }}

// who the program is on Azure. Give this identity the right to use your storage, vault or models
resource me 'Microsoft.ManagedIdentity/userAssignedIdentities@2023-01-31' = {{ name: '{name}', location: location }}

resource mayPull 'Microsoft.Authorization/roleAssignments@2022-04-01' = {{
  name: guid(store.id, '{name}', 'AcrPull')
  scope: store
  properties: {{
    principalId: me.properties.principalId
    principalType: 'ServicePrincipal'
    roleDefinitionId: subscriptionResourceId('Microsoft.Authorization/roleDefinitions', '7f951dda-4ed3-4680-a7ca-43fe172d538d')
  }}
}}

resource logs 'Microsoft.OperationalInsights/workspaces@2022-10-01' = {{
  name: '{name}-logs'
  location: location
  properties: {{ sku: {{ name: 'PerGB2018' }}, retentionInDays: 30 }}
}}

resource place 'Microsoft.App/managedEnvironments@2024-03-01' = {{
  name: '{name}-place'
  location: location
  properties: {{
    appLogsConfiguration: {{
      destination: 'log-analytics'
      logAnalyticsConfiguration: {{ customerId: logs.properties.customerId, sharedKey: logs.listKeys().primarySharedKey }}
    }}
  }}
}}

resource app 'Microsoft.App/containerApps@2024-03-01' = {{
  name: '{name}'
  location: location
  dependsOn: [ mayPull ]
  identity: {{ type: 'UserAssigned', userAssignedIdentities: {{ '${{me.id}}': {{}} }} }}
  properties: {{
    managedEnvironmentId: place.id
    configuration: {{
      ingress: {{ external: true, targetPort: {port}, allowInsecure: false }}
      registries: [ {{ server: '${{registry}}.azurecr.io', identity: me.id }} ]
      secrets: [
{secrets}      ]
    }}
    template: {{
      terminationGracePeriodSeconds: 30
      containers: [
        {{
          name: 'app'
          image: image
          resources: {{ cpu: json('0.25'), memory: '0.5Gi' }}
          env: [
            {{ name: 'LAKEREK_PROXIES', value: '1' }}
            {{ name: 'AZURE_CLIENT_ID', value: me.properties.clientId }}
{env}          ]
          probes: [
            {{ type: 'Startup', httpGet: {{ path: '/health', port: {port} }}, periodSeconds: 2, failureThreshold: 10 }}
            {{ type: 'Readiness', httpGet: {{ path: '/health', port: {port} }}, periodSeconds: 5 }}
          ]
        }}
      ]
      scale: {{ minReplicas: {copies}, maxReplicas: {most} }}
    }}
  }}
}}

output address string = 'https://${{app.properties.configuration.ingress.fqdn}}'
", most = if copies > 1 { 10 } else { 1 })
}
fn read_me(name: &str, n: &Needs, copies: usize, keys: &[String], file: &str) -> String {
    let mut o = format!("# {name}, ready to run anywhere\n\nMade by `lakerek ship {file}`. Make it again after you change the program: it writes these files anew.\n\n");
    if !n.settings.is_empty() {
        o.push_str("## Settings\n\n| Name | If you leave it out |\n| --- | --- |\n");
        for (s, r) in &n.settings { o.push_str(&format!("| `{}` | {} |\n", s, r.as_ref().map_or("**it has to be filled in**".into(), |r| format!("`{}`", r)))); }
        o.push('\n');
    }
    if !n.writes.is_empty() { o.push_str(&format!("It runs as one copy, because {}. With a PostgreSQL database it can run on many computers at once.\n\n", n.writes.join(", and "))); }
    let with = if keys.is_empty() { String::new() } else { format!(" {}", keys.iter().map(|k| format!("-e {}=...", k)).collect::<Vec<_>>().join(" ")) };
    let port = if n.port > 0 { format!(" -p {0}:{0}", n.port) } else { String::new() };
    o.push_str(&format!("## Docker\n\n```\ndocker build -t {name} .\ndocker run{port}{with} {name}\n```\n\nOr everything at once{}: `docker compose up --build`{}\n\n", if n.db.is_some() { ", with a database" } else { "" }, if n.db.is_some() || !keys.is_empty() { ". It asks for its passwords in a file called `.env`" } else { "" }));
    o.push_str("## Kubernetes\n\n```\n");
    if !keys.is_empty() { o.push_str(&format!("kubectl create secret generic {name} {}\n", keys.iter().map(|k| format!("--from-literal={}=...", k)).collect::<Vec<_>>().join(" "))); }
    o.push_str(&format!("kubectl apply -f kubernetes.yaml\nkubectl {}\n```\n\nIt runs {}. It asks for very little: no root, no extra rights, and its disk can't be changed{}.\n", if n.port > 0 || n.stays { format!("rollout status deployment/{}", name) } else { format!("logs --follow job/{}", name) }, if copies > 1 { "2 copies, and up to 10 when it's busy" } else { "1 copy" }, if n.port > 0 { ". `/health` says if a copy is well, and a copy that has to stop finishes its visitors first" } else { "" }));
    if n.port > 0 {
        let over: String = keys.iter().map(|k| format!(" {}=...", aws_name(k))).collect();
        let az: String = keys.iter().map(|k| format!(" the{}=...", aws_name(k))).collect();
        o.push_str(&format!("\n## Amazon\n\nPut the program in Amazon ECR first (`docker push`). Then pick one:\n\n```\n# only on while somebody uses it\naws cloudformation deploy --template-file aws-lambda.yaml --stack-name {name} --capabilities CAPABILITY_IAM --parameter-overrides Image=...{over}\n# always on\naws cloudformation deploy --template-file aws-ecs.yaml --stack-name {name} --capabilities CAPABILITY_IAM --parameter-overrides Image=... Vpc=... Subnets=...,...{over}\n```\n\n## Azure\n\n```\naz acr build --registry my-registry --image {name}:1 .\naz deployment group create --resource-group my-group --template-file azure.bicep --parameters image=my-registry.azurecr.io/{name}:1 registry=my-registry{az}\n```\n\nThese make things that cost money until you take them away again.\n"));
    }
    o
}
