# Runs inside the Flagsmith container (`flagsmith shell < this file`). Idempotent.
# Creates a local admin, an organisation, a project and an organisation API key, then prints one JSON line.
import json
import os

from api_keys.models import MasterAPIKey
from organisations.models import Organisation, OrganisationRole
from projects.models import Project
from users.models import FFAdminUser

email = os.environ.get("DEMO_ADMIN_EMAIL", "demo@tachos.local")
password = os.environ["DEMO_ADMIN_PASSWORD"]

user, created = FFAdminUser.objects.get_or_create(email=email, defaults={"first_name": "Demo", "last_name": "Admin"})
if created:
    user.set_password(password)
    user.save()

org = Organisation.objects.filter(users=user).first()
if org is None:
    org = Organisation.objects.create(name="Tachos demo")
    user.add_organisation(org, OrganisationRole.ADMIN)

project = Project.objects.filter(organisation=org).first() or Project.objects.create(name="tachos", organisation=org)

_, key = MasterAPIKey.objects.create_key(name="tachos-demo", organisation=org, is_admin=True)
print("TACHOS_BOOTSTRAP " + json.dumps({"email": email, "created": created, "organisation": org.id, "project": project.id, "key": key}))
